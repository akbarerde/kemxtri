//! QR UID capacity: reserve every requested space on the checkout's transaction
//! before an invoice exists, so a shortage in any space stops the whole checkout.
//!
//! The rules live in `wristbands.reserve_uid_capacity`; this module validates the
//! request with the same format rules Studio uses and names the failures.

use kemxtri_postgres::Tx;
use kemxtri_production::DecimalNumberFormat;
use serde_json::json;
use uuid::Uuid;

/// Most codes one space may reserve in a checkout (the SQL function enforces the same bound).
pub const MAX_QUANTITY: u32 = 1_000_000;

/// Latest expiry accepted, 9999-12-31T23:59:59Z in milliseconds.
const MAX_EXPIRY_MS: i64 = 253_402_300_799_000;

/// One QR UID space a checkout needs: `quantity` unique codes of `prefix` plus
/// `digits` digits for one order item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UidSpace {
    pub item_id: Uuid,
    pub prefix: String,
    pub digits: u32,
    pub quantity: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum UidCapacityError {
    /// The request breaks a numbering rule or reuses a checkout key with other values.
    #[error("{0}")]
    Invalid(&'static str),
    /// Some space cannot supply the quantity. Nothing was reserved.
    #[error("Insufficient UID capacity")]
    InsufficientCapacity,
    /// The legacy Studio history is not recorded as complete for the registry's current state.
    #[error("Legacy UID coverage is unavailable")]
    CoverageUnavailable,
    /// Another transaction held a registry or reservation lock too long. Nothing
    /// was reserved; retry the checkout.
    #[error("UID capacity is busy")]
    Busy,
    /// The checkout's reservation was released after it expired.
    #[error("UID reservation was released")]
    Released,
    #[error(transparent)]
    Storage(postgres::Error),
}

impl From<postgres::Error> for UidCapacityError {
    fn from(error: postgres::Error) -> Self {
        let Some(db) = error.as_db_error() else {
            return Self::Storage(error);
        };
        match (db.code().code(), db.message()) {
            ("55P03", _) => Self::Busy,
            ("P0001", "Insufficient UID capacity") => Self::InsufficientCapacity,
            ("55000", "Legacy UID coverage is unavailable") => Self::CoverageUnavailable,
            ("55000", "UID reservation was released") => Self::Released,
            ("22023", "UID reservation retry differs from the original") => {
                Self::Invalid("The checkout was already reserved with a different request.")
            }
            ("22023", _) => Self::Invalid("The UID reservation request is not valid."),
            _ => Self::Storage(error),
        }
    }
}

/// Reserves all `spaces` for `checkout`, expiring at `expires_at_ms`. Run it on
/// the checkout's transaction and propagate any error so the transaction rolls
/// back before the invoice is created. A retry with the same request and expiry
/// succeeds without taking more capacity; an expiry in the past is invalid.
pub fn reserve(
    tx: &Tx<'_>,
    organizer: Uuid,
    checkout: Uuid,
    spaces: &[UidSpace],
    expires_at_ms: i64,
) -> Result<(), UidCapacityError> {
    if !(1..=MAX_EXPIRY_MS).contains(&expires_at_ms) {
        return Err(UidCapacityError::Invalid("The expiry is not valid."));
    }
    let mut items = Vec::with_capacity(spaces.len());
    for space in spaces {
        // Same bounds as the SQL function: up to 4 ASCII letters or digits, 1 to 10 digits.
        let format = DecimalNumberFormat::qr_uid(&space.prefix, space.digits)
            .ok_or(UidCapacityError::Invalid("The UID format is not valid."))?;
        if space.quantity == 0 || space.quantity > MAX_QUANTITY {
            return Err(UidCapacityError::Invalid("The quantity is not valid."));
        }
        if u64::from(space.quantity) > format.capacity() {
            return Err(UidCapacityError::InsufficientCapacity);
        }
        items.push(json!({
            "item_id": space.item_id.to_string(),
            "prefix": format.prefix(),
            "digits": space.digits,
            "quantity": space.quantity,
        }));
    }
    tx.query_one(
        "SELECT wristbands.reserve_uid_capacity($1::text::uuid, $2::text::uuid, $3,
                    to_timestamp($4::bigint / 1000.0))",
        &[
            &organizer.to_string(),
            &checkout.to_string(),
            &serde_json::Value::Array(items),
            &expires_at_ms,
        ],
    )?;
    Ok(())
}

/// Releases `checkout`'s reservation once its deadline has passed. Call it only
/// after any payment for the checkout has been settled. Returns whether it released one.
pub fn release_expired(
    tx: &Tx<'_>,
    organizer: Uuid,
    checkout: Uuid,
) -> Result<bool, UidCapacityError> {
    Ok(tx
        .query_one(
            "SELECT wristbands.release_expired_uid_capacity($1::text::uuid, $2::text::uuid)",
            &[&organizer.to_string(), &checkout.to_string()],
        )?
        .try_get(0)?)
}

/// The first and last printed number of a consecutive range of `quantity` items
/// starting at `first` (at most six digits, zeros kept). Printed numbers are not
/// globally unique; only the QR UIDs reserved above are.
pub fn printed_range(
    prefix: &str,
    digits: u32,
    first: u64,
    quantity: u32,
) -> Result<(String, String), UidCapacityError> {
    const INVALID: UidCapacityError =
        UidCapacityError::Invalid("The printed number range is not valid.");
    let format = DecimalNumberFormat::printed_number(prefix, digits).ok_or(INVALID)?;
    let last = format
        .last_number(first, u64::from(quantity))
        .ok_or(INVALID)?;
    Ok((
        format.code(first).ok_or(INVALID)?,
        format.code(last).ok_or(INVALID)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::printed_range;

    #[test]
    fn printed_range_keeps_zeros_and_stops_at_six_digits() {
        assert_eq!(
            printed_range("vip", 6, 601, 400).unwrap(),
            ("VIP000601".into(), "VIP001000".into())
        );
        assert!(printed_range("vip", 6, 999_999, 2).is_err());
        assert!(printed_range("vip", 7, 1, 1).is_err());
        assert!(printed_range("vip", 6, 1, 0).is_err());
        assert!(printed_range("VIPXY", 6, 1, 1).is_err());
    }
}
