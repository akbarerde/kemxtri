//! Inventory items and their rules.

use kemxtri_kernel::define_id;

define_id!(ItemId);
define_id!(OpnameId);

/// The calendar year of `unix_ms` at `utc_offset_minutes` east of UTC.
pub(crate) fn local_year(unix_ms: i64, utc_offset_minutes: i32) -> i64 {
    let days = (unix_ms + i64::from(utc_offset_minutes) * 60_000).div_euclid(86_400_000);
    // Days since 1970-01-01 to a civil year (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    yoe + era * 400 + i64::from(mp >= 10)
}

/// The category whose items are wristband materials.
pub const MATERIAL_CATEGORY: &str = "Material";

pub(crate) const STOCK_NOTE_MAX: usize = 160;
/// A stock movement's reference (a supplier invoice number, a document).
/// Maximum stored reference length, in characters.
pub const STOCK_REFERENCE_MAX: usize = 60;

/// The most units an item can hold or a movement can carry.
pub(crate) const MAX_UNITS: i64 = 4_294_967_295;
/// The largest amount of money, in Rupiah, an input can carry.
pub(crate) const MAX_RUPIAH: f64 = 1e13;

/// Units of measure; [`uom_allows_decimals`] says which take fractions.
pub(crate) const SUPPORTED_UOMS: [&str; 7] = ["pcs", "sheet", "pack", "roll", "m", "l", "kg"];

/// The unit materials are stocked in: one sheet holds 30 wristbands.
pub(crate) const SHEET_UOM: &str = "sheet";

/// Whether quantities in `uom` may have up to 3 decimals (else whole).
pub(crate) fn uom_allows_decimals(uom: &str) -> bool {
    matches!(uom, "m" | "l" | "kg")
}

/// A value that breaks an item rule. `field` names the offending input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DomainError {
    /// The text is empty after trimming.
    Empty { field: &'static str },
    /// The text has more than `max` characters.
    TooLong { field: &'static str, max: usize },
    /// Not a quantity from 0 to [`MAX_UNITS`]: negative, too large, more
    /// than 3 decimals, or any decimals when `whole`.
    Quantity { field: &'static str, whole: bool },
    /// Not an amount from 0 with at most 2 decimals.
    Money { field: &'static str },
}

/// A quantity in thousandths of its unit (1 sheet = 1000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) struct Qty(pub(crate) i64);

impl Qty {
    /// `units` as entered: refused when negative, above [`MAX_UNITS`],
    /// with more than 3 decimals, or with any decimals unless `decimals`.
    pub(crate) fn from_units(
        units: f64,
        decimals: bool,
        field: &'static str,
    ) -> Result<Self, DomainError> {
        let error = DomainError::Quantity {
            field,
            whole: !decimals,
        };
        if !units.is_finite() || units < 0.0 || units > MAX_UNITS as f64 {
            return Err(error);
        }
        let milli = scaled_whole(units, 1000.0).ok_or(error.clone())?;
        if !decimals && milli % 1000 != 0 {
            return Err(error);
        }
        Ok(Self(milli))
    }

    pub(crate) fn sheets(count: u32) -> Self {
        Self(i64::from(count) * 1000)
    }

    pub(crate) fn units(self) -> f64 {
        self.0 as f64 / 1000.0
    }
}

/// Money in sen (Rupiah × 100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) struct Money(pub(crate) i64);

impl Money {
    /// `rupiah` as entered: refused when negative, too large, or with more
    /// than 2 decimals.
    pub(crate) fn from_rupiah(rupiah: f64, field: &'static str) -> Result<Self, DomainError> {
        let error = DomainError::Money { field };
        if !rupiah.is_finite() || rupiah < 0.0 || rupiah > MAX_RUPIAH {
            return Err(error);
        }
        scaled_whole(rupiah, 100.0).map(Self).ok_or(error)
    }

    pub(crate) fn rupiah(self) -> f64 {
        self.0 as f64 / 100.0
    }
}

/// `value × scale` as a whole number, or `None` when `value` has more
/// decimals than `scale` holds (beyond floating-point noise).
fn scaled_whole(value: f64, scale: f64) -> Option<i64> {
    let scaled = value * scale;
    let whole = scaled.round();
    ((scaled - whole).abs() <= 1e-6 * scaled.abs().max(1.0)).then_some(whole as i64)
}

/// An item's code: 1 to 20 characters, unique ignoring case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemCode(String);

impl ItemCode {
    pub(crate) const MAX: usize = 20;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "code", Self::MAX).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// What a stock movement records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MovementKind {
    /// A receipt, with its unit cost.
    In,
    /// An issue.
    Out,
    /// The difference a posted Stock Opname found.
    Opname,
    /// Sheets a Generate run printed.
    Production,
}

impl MovementKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Opname => "opname",
            Self::Production => "production",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            "opname" => Some(Self::Opname),
            "production" => Some(Self::Production),
            _ => None,
        }
    }
}

pub(crate) fn bounded_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, DomainError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(DomainError::Empty { field });
    }
    if value.chars().count() > max {
        return Err(DomainError::TooLong { field, max });
    }
    Ok(value.to_owned())
}

/// An item's name: 1 to 40 characters, as long as a wristband's material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemName(String);

impl ItemName {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "name", Self::MAX).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The name compared without case.
    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// An item's category: 1 to 40 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemCategory(String);

impl ItemCategory {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "category", Self::MAX).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The category compared without case.
    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// One item in the warehouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) specifications: String,
    pub(crate) uom: String,
    pub(crate) id: ItemId,
    pub(crate) code: ItemCode,
    pub(crate) name: ItemName,
    pub(crate) category: ItemCategory,
    pub(crate) min_stock: Qty,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
    /// After the newest movement.
    pub(crate) on_hand: Qty,
    /// Stock value after the newest movement.
    pub(crate) value: Money,
    /// The sheets wristbands still to print have reserved.
    pub(crate) reserved: Qty,
    pub(crate) version: i64,
}

impl Item {
    /// Average cost per unit, in sen (0 with no stock).
    pub(crate) fn avg_cost_sen(&self) -> f64 {
        if self.on_hand.0 == 0 {
            0.0
        } else {
            self.value.0 as f64 * 1000.0 / self.on_hand.0 as f64
        }
    }
}

pub(crate) struct StockMovement {
    pub(crate) id: i64,
    pub(crate) item_code: String,
    pub(crate) item_name: String,
    pub(crate) item_category: String,
    pub(crate) kind: MovementKind,
    /// Signed.
    pub(crate) qty: Qty,
    pub(crate) balance_after: Qty,
    pub(crate) unit_cost: Money,
    /// Signed.
    pub(crate) value: Money,
    pub(crate) reference: String,
    pub(crate) note: String,
    pub(crate) recorded_at_ms: i64,
}
