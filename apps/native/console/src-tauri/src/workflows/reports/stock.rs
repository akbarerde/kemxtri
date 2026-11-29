use kemxtri_finance::{AccountRole, Finance};
use kemxtri_inventory::{Inventory, ItemDto, StockMovementDto};
use kemxtri_kernel::clock::SystemClock;
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;
use time::UtcOffset;

use super::Period;
use crate::error::CommandError;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StockReportDto {
    items: Vec<ItemDto>,
    movements: Vec<StockMovementDto>,
    stock_value_sen: String,
    inventory_books_sen: String,
    difference_sen: String,
}

pub fn build(
    conn: &Connection,
    period: Period,
    offset: UtcOffset,
) -> Result<StockReportDto, CommandError> {
    let inventory = Inventory::new(conn, &SystemClock);
    let finance = Finance::new(conn, &SystemClock, offset.whole_minutes().into());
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
