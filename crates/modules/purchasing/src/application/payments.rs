use kemxtri_kernel::message::Message;

use super::facade::{require_status, same_supplier};
use crate::domain::{date, money, rupiah, text};
use crate::infrastructure::postgres::NewDetails;
use crate::{
    PaymentMadeDto, PaymentMadeInput, PurchaseKind, PurchaseStatus, Purchasing, PurchasingError,
    SupplierSnapshot,
};

impl Purchasing<'_, '_> {
    pub fn get_payment(&self, id: &str) -> Result<PaymentMadeDto, PurchasingError> {
        let kind = PurchaseKind::Payment;
        let header = self.repo.get(kind, id)?;
        let (bill_id, method, reference) = self.repo.payment_fields(id)?;
        Ok(PaymentMadeDto {
            summary: header.summary(kind, ""),
            bill_id,
            method,
            reference,
            notes: header.notes,
            version: header.version as f64,
        })
    }

    pub fn record_payment(
        &self,
        bill_id: &str,
        input: PaymentMadeInput,
        supplier: SupplierSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<PaymentMadeDto, PurchasingError> {
        self.repo.atomically(|| {
            let bill = self.repo.get_locked(PurchaseKind::Bill, bill_id)?;
            require_status(
                &bill,
                PurchaseStatus::Posted,
                "error.purchasing.billNotPosted",
            )?;
            same_supplier(&bill.supplier.id, &supplier)?;
            let amount = money(input.amount, "amount")?;
            let outstanding = bill.total_sen - bill.paid_sen;
            if amount == 0 || amount > outstanding {
                return Err(PurchasingError::Invalid {
                    field: "amount",
                    message: Message::new("error.purchasing.paymentLimit")
                        .with("outstanding", rupiah(outstanding)),
                });
            }
            let reference = text(&input.reference, "reference", 60, false)?;
            let header = self.insert_new(
                NewDetails::Payment {
                    bill_id,
                    method: input.method,
                    reference: &reference,
                },
                &date(&input.date, "date")?.to_string(),
                supplier,
                text(&input.notes, "notes", 500, false)?,
                amount,
                utc_offset_minutes,
            )?;
            self.get_payment(&header.id)
        })
    }

    pub fn void_payment(&self, id: &str) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Payment;
            let header = self.repo.get_locked(kind, id)?;
            require_status(
                &header,
                PurchaseStatus::Recorded,
                "error.purchasing.paymentNotRecorded",
            )?;
            Ok(self.repo.set_status(kind, id, PurchaseStatus::Void)?)
        })
    }
}
