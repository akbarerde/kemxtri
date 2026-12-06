//! Wristband fulfillment after a verified payment confirmation.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rates {
    pub currency: String,
    pub unit_minor_by_item: BTreeMap<String, i64>,
    pub shipping_minor: i64,
    pub tax_minor: i64,
}

#[derive(Clone, Debug)]
pub struct VerifiedPayment {
    pub order_id: String,
    pub invoice_id: String,
    pub paid_at_unix_nanos: i128,
    pub paid_minor: i64,
    pub currency: String,
    pub due_at_unix_nanos: i128,
    pub invoice_total_minor: i64,
    pub quantities_by_item: BTreeMap<String, u32>,
    pub original_rates: Rates,
    pub requires_uid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closure {
    InsufficientUidCapacity,
    IncreasedRates { checkout_offer: Rates },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RateRefund {
    pub item_minor: BTreeMap<String, i64>,
    pub shipping_minor: i64,
    pub total_minor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Fulfill {
        rates: Rates,
        total_minor: i64,
        refund: Option<RateRefund>,
    },
    Close {
        reason: Closure,
        refund_minor: i64,
    },
}

pub enum LockedPayment {
    Pending(VerifiedPayment),
    Decided(Decision),
    SettledByAnotherPayment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Decided(Decision),
    SettledByAnotherPayment,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfirmationError<E> {
    Store(E),
    InvalidInvoice,
    InvalidRates,
}

pub trait ConfirmationStore {
    type Error;

    /// Run all reads and writes together, rolling back on every error.
    fn atomically<T>(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<T, ConfirmationError<Self::Error>>,
    ) -> Result<T, ConfirmationError<Self::Error>>;

    /// Load the verified provider transaction by its internal attempt ID.
    /// Lock the parent order across all its invoices, expiry and confirmations.
    /// Return the attempt's outcome before checking another settlement.
    fn lock_payment(&mut self, payment_attempt_id: &str) -> Result<LockedPayment, Self::Error>;

    /// Check the paid invoice's complete demand using the checkout allocator.
    /// Include reusable holds across the order's invoices and keep both the
    /// requested and currently held UID spaces locked through commit.
    fn lock_uid_capacity(&mut self, payment: &VerifiedPayment) -> Result<bool, Self::Error>;

    /// Keep exactly the UID demand of the paid invoice for this order.
    /// Reuse live holds and release any holds superseded by that demand.
    fn restore_uids(&mut self, payment: &VerifiedPayment) -> Result<(), Self::Error>;

    /// Release all live holds for the order, across all its invoices.
    fn release_order_uids(&mut self, order_id: &str) -> Result<(), Self::Error>;

    /// Read rates applicable when the provider recorded payment for the invoice's
    /// exact items, quantities, delivery address and shipping service.
    /// Unavailable data is a retryable store error.
    fn rates_at_payment(&mut self, payment: &VerifiedPayment) -> Result<Rates, Self::Error>;

    /// Persist the first decision for this attempt, including the order
    /// transition and any refund obligation, within the same transaction.
    fn record(&mut self, payment_attempt_id: &str, decision: &Decision) -> Result<(), Self::Error>;
}

pub fn confirm<S: ConfirmationStore>(
    store: &mut S,
    payment_attempt_id: &str,
) -> Result<Outcome, ConfirmationError<S::Error>> {
    store.atomically(|tx| {
        let payment = match tx
            .lock_payment(payment_attempt_id)
            .map_err(ConfirmationError::Store)?
        {
            LockedPayment::Decided(decision) => return Ok(Outcome::Decided(decision)),
            LockedPayment::SettledByAnotherPayment => return Ok(Outcome::SettledByAnotherPayment),
            LockedPayment::Pending(payment) => payment,
        };
        let invoice_total = payment.original_rates.total(&payment.quantities_by_item);
        if payment.paid_minor <= 0
            || payment.paid_minor != payment.invoice_total_minor
            || invoice_total != Some(payment.invoice_total_minor)
            || payment.currency != payment.original_rates.currency
        {
            return Err(ConfirmationError::InvalidInvoice);
        }

        let decision = if payment.requires_uid
            && !tx
                .lock_uid_capacity(&payment)
                .map_err(ConfirmationError::Store)?
        {
            Decision::Close {
                reason: Closure::InsufficientUidCapacity,
                refund_minor: payment.paid_minor,
            }
        } else if payment.paid_at_unix_nanos <= payment.due_at_unix_nanos {
            Decision::Fulfill {
                rates: payment.original_rates.clone(),
                total_minor: payment.invoice_total_minor,
                refund: None,
            }
        } else {
            let rates = tx
                .rates_at_payment(&payment)
                .map_err(ConfirmationError::Store)?;
            compare_rates(&payment, rates).ok_or(ConfirmationError::InvalidRates)?
        };

        match decision {
            Decision::Fulfill { .. } if payment.requires_uid => tx.restore_uids(&payment),
            _ => tx.release_order_uids(&payment.order_id),
        }
        .map_err(ConfirmationError::Store)?;
        tx.record(payment_attempt_id, &decision)
            .map_err(ConfirmationError::Store)?;
        Ok(Outcome::Decided(decision))
    })
}

impl Rates {
    pub fn total(&self, quantities: &BTreeMap<String, u32>) -> Option<i64> {
        if quantities.is_empty()
            || self.unit_minor_by_item.len() != quantities.len()
            || self.shipping_minor < 0
            || self.tax_minor < 0
        {
            return None;
        }
        let order_charges = self.shipping_minor.checked_add(self.tax_minor)?;
        quantities
            .iter()
            .try_fold(order_charges, |total, (item, &quantity)| {
                let &unit = self.unit_minor_by_item.get(item)?;
                if quantity == 0 || unit < 0 {
                    return None;
                }
                total.checked_add(unit.checked_mul(i64::from(quantity))?)
            })
    }
}

fn compare_rates(payment: &VerifiedPayment, mut rates: Rates) -> Option<Decision> {
    if rates.currency != payment.currency {
        return None;
    }
    rates.total(&payment.quantities_by_item)?;
    let original = &payment.original_rates;
    if rates.shipping_minor > original.shipping_minor
        || rates
            .unit_minor_by_item
            .iter()
            .any(|(item, &unit)| unit > original.unit_minor_by_item[item])
    {
        return Some(Decision::Close {
            reason: Closure::IncreasedRates {
                checkout_offer: rates,
            },
            refund_minor: payment.paid_minor,
        });
    }

    // The late-payment adjustment applies to item prices and shipping.
    rates.tax_minor = original.tax_minor;
    let total_minor = rates.total(&payment.quantities_by_item)?;
    let refund = (total_minor < payment.invoice_total_minor).then(|| {
        let item_minor = payment
            .quantities_by_item
            .iter()
            .filter_map(|(item, &quantity)| {
                let reduction = original.unit_minor_by_item[item] - rates.unit_minor_by_item[item];
                (reduction > 0).then(|| (item.clone(), reduction * i64::from(quantity)))
            })
            .collect();
        RateRefund {
            item_minor,
            shipping_minor: original.shipping_minor - rates.shipping_minor,
            total_minor: payment.invoice_total_minor - total_minor,
        }
    });
    Some(Decision::Fulfill {
        rates,
        total_minor,
        refund,
    })
}

#[cfg(test)]
mod tests;
