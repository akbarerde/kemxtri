use std::collections::HashSet;

use thiserror::Error;

kemxtri_kernel::define_id!(WristbandItemId);
kemxtri_kernel::define_id!(PaymentId);
kemxtri_kernel::define_id!(AddressSnapshotId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShippingRoute {
    pub address_snapshot_id: AddressSnapshotId,
    pub courier: String,
    pub service: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShipmentLine {
    pub item_id: WristbandItemId,
    pub quantity: u32,
    pub weight_grams: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shipment {
    pub route: ShippingRoute,
    pub lines: Vec<ShipmentLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShippingQuote {
    pub shipment: Shipment,
    pub amount_rp: u64,
}

#[derive(Debug, Clone)]
pub struct PaidPayment {
    pub id: PaymentId,
    pub total_rp: u64,
    pub shipping_rp: u64,
    /// Prior shipping adjustments outside the item cancellation history.
    pub shipping_refund_allocated_rp: u64,
    pub route: ShippingRoute,
}

#[derive(Debug, Clone)]
pub struct PaidItem {
    pub shipment: ShipmentLine,
    /// The item's entire share of the original payment, including any allocated tax.
    pub paid_rp: u64,
    /// Prior price adjustments outside the item cancellation history.
    pub price_refund_allocated_rp: u64,
    pub production_started: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefundObligation {
    pub payment_id: PaymentId,
    pub item_id: WristbandItemId,
    pub item_rp: u64,
    pub shipping_rp: u64,
}

impl RefundObligation {
    pub fn total_rp(&self) -> u64 {
        self.item_rp + self.shipping_rp
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCancellation {
    pub item_id: WristbandItemId,
    pub quantity: u32,
    pub remaining_quote: Option<ShippingQuote>,
    pub refund: Option<RefundObligation>,
    pub order_closed: bool,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum CancellationError {
    #[error("paid order snapshot is inconsistent")]
    InvalidSnapshot,
    #[error("item does not belong to the paid order")]
    UnknownItem,
    #[error("cancellation quantity must equal the full item quantity")]
    Quantity,
    #[error("an item batch has already started physical production")]
    ProductionStarted,
    #[error("item was cancelled")]
    Cancelled,
    #[error("shipping quote must match the current remaining shipment")]
    ShippingQuoteMismatch,
}

#[derive(Debug)]
struct OrderItem {
    paid: PaidItem,
    cancellation: Option<ItemCancellation>,
}

/// Per-item rules for an already-paid order. Persist cancellation, refund and work changes
/// under the same order-level transaction as the first physical production transition.
#[derive(Debug)]
pub struct PaidOrder {
    payment: PaidPayment,
    items: Vec<OrderItem>,
}

impl PaidOrder {
    pub fn new(payment: PaidPayment, items: Vec<PaidItem>) -> Result<Self, CancellationError> {
        let mut item_ids = HashSet::new();
        let total_rp = items.iter().try_fold(payment.shipping_rp, |total, item| {
            total.checked_add(item.paid_rp)
        });
        if items.is_empty()
            || total_rp != Some(payment.total_rp)
            || payment.shipping_refund_allocated_rp > payment.shipping_rp
            || items.iter().any(|item| {
                item.shipment.quantity == 0
                    || item.price_refund_allocated_rp > item.paid_rp
                    || !item_ids.insert(item.shipment.item_id)
            })
        {
            return Err(CancellationError::InvalidSnapshot);
        }
        Ok(Self {
            payment,
            items: items
                .into_iter()
                .map(|paid| OrderItem {
                    paid,
                    cancellation: None,
                })
                .collect(),
        })
    }

    /// Restore saved cancellations in application order using their recorded quotes and amounts.
    /// The payment and item adjustments exclude the refunds in `cancellations`.
    pub fn restore(
        payment: PaidPayment,
        items: Vec<PaidItem>,
        cancellations: Vec<ItemCancellation>,
    ) -> Result<Self, CancellationError> {
        let mut order = Self::new(payment, items)?;
        let mut cancelled = HashSet::new();
        for saved in cancellations {
            if !cancelled.insert(saved.item_id) {
                return Err(CancellationError::InvalidSnapshot);
            }
            let restored = order
                .cancel_item(saved.item_id, saved.quantity, saved.remaining_quote.clone())
                .map_err(|_| CancellationError::InvalidSnapshot)?;
            if *restored != saved {
                return Err(CancellationError::InvalidSnapshot);
            }
        }
        Ok(order)
    }

    pub fn fulfillment_items(&self) -> impl Iterator<Item = ShipmentLine> + '_ {
        self.items
            .iter()
            .filter(|item| item.cancellation.is_none())
            .map(|item| item.paid.shipment)
    }

    pub fn start_production(&mut self, item_id: WristbandItemId) -> Result<(), CancellationError> {
        let index = self.item_index(item_id)?;
        let item = &mut self.items[index];
        if item.cancellation.is_some() {
            return Err(CancellationError::Cancelled);
        }
        item.paid.production_started = true;
        Ok(())
    }

    /// Returns the quote basis for a new partial cancellation. A retry and the last item
    /// need no quote. The caller must obtain the price from its trusted rating source.
    pub fn remaining_shipment(
        &self,
        item_id: WristbandItemId,
        quantity: u32,
    ) -> Result<Option<Shipment>, CancellationError> {
        let index = self.cancellation_index(item_id, quantity)?;
        Ok(self.shipment_after(index))
    }

    pub fn cancel_item(
        &mut self,
        item_id: WristbandItemId,
        quantity: u32,
        quote: Option<ShippingQuote>,
    ) -> Result<&ItemCancellation, CancellationError> {
        let index = self.cancellation_index(item_id, quantity)?;
        if self.items[index].cancellation.is_some() {
            return Ok(self.items[index].cancellation.as_ref().unwrap());
        }

        let shipment = self.shipment_after(index);
        if quote.as_ref().map(|quote| &quote.shipment) != shipment.as_ref() {
            return Err(CancellationError::ShippingQuoteMismatch);
        }
        let remaining_shipping_rp = quote.as_ref().map_or(0, |quote| quote.amount_rp);
        let shipping_allocated_rp = self.payment.shipping_refund_allocated_rp
            + self
                .items
                .iter()
                .filter_map(|item| item.cancellation.as_ref()?.refund.as_ref())
                .map(|refund| refund.shipping_rp)
                .sum::<u64>();
        let shipping_rp = (self.payment.shipping_rp - shipping_allocated_rp)
            .saturating_sub(remaining_shipping_rp);
        let item = &mut self.items[index];
        let item_rp = item.paid.paid_rp - item.paid.price_refund_allocated_rp;
        let refund = (item_rp != 0 || shipping_rp != 0).then_some(RefundObligation {
            payment_id: self.payment.id,
            item_id,
            item_rp,
            shipping_rp,
        });
        Ok(item.cancellation.insert(ItemCancellation {
            item_id,
            quantity,
            order_closed: shipment.is_none(),
            remaining_quote: quote,
            refund,
        }))
    }

    fn item_index(&self, item_id: WristbandItemId) -> Result<usize, CancellationError> {
        self.items
            .iter()
            .position(|item| item.paid.shipment.item_id == item_id)
            .ok_or(CancellationError::UnknownItem)
    }

    fn cancellation_index(
        &self,
        item_id: WristbandItemId,
        quantity: u32,
    ) -> Result<usize, CancellationError> {
        let index = self.item_index(item_id)?;
        let item = &self.items[index];
        if quantity != item.paid.shipment.quantity {
            return Err(CancellationError::Quantity);
        }
        if item.paid.production_started {
            return Err(CancellationError::ProductionStarted);
        }
        Ok(index)
    }

    fn shipment_after(&self, index: usize) -> Option<Shipment> {
        let item = &self.items[index];
        if item.cancellation.is_some() {
            return None;
        }
        let mut lines: Vec<_> = self
            .fulfillment_items()
            .filter(|line| line.item_id != item.paid.shipment.item_id)
            .collect();
        lines.sort_unstable_by_key(|line| line.item_id);
        (!lines.is_empty()).then(|| Shipment {
            route: self.payment.route.clone(),
            lines,
        })
    }
}
