use kemxtri_finance::{AccountRole, Finance};
use kemxtri_inventory::{Inventory, ItemDto, StockMovementDto};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use serde::Serialize;
use time::UtcOffset;

use super::Period;

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StockReportDto {
    items: Vec<ItemDto>,
    movements: Vec<StockMovementDto>,
    stock_value_sen: String,
    inventory_books_sen: String,
    difference_sen: String,
}

pub fn build(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    period: Period,
    offset: UtcOffset,
) -> Result<StockReportDto, CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    let finance = Finance::new(tx, clock, audit, offset.whole_minutes().into());
    let stock = i128::from(inventory.stock_value_sen()?);
    let account = finance.account_for_role(AccountRole::Inventory)?;
    let books = finance.account_net_debits(&account)?;
    let local_midnight_ms =
        |date: time::Date| date.midnight().assume_offset(offset).unix_timestamp() * 1_000;
    let movements = inventory.movements_between(
        local_midnight_ms(period.from),
        local_midnight_ms(period.to) + 86_399_999,
    )?;
    Ok(StockReportDto {
        items: inventory.list_items()?,
        movements,
        stock_value_sen: stock.to_string(),
        inventory_books_sen: books.to_string(),
        difference_sen: (stock - books).to_string(),
    })
}
