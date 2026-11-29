use kemxtri_kernel::message::Message;
use tauri::State;
use time::UtcOffset;

use crate::{
    error::CommandError,
    state::AppState,
    workflows::reports::{Period, date, financial, purchasing, sales, stock},
};

fn offset(minutes: i32) -> Result<UtcOffset, CommandError> {
    UtcOffset::from_whole_seconds(minutes.saturating_mul(60)).map_err(|_| {
        CommandError::validation(
            "utcOffsetMinutes",
            Message::new("error.finance.invalidOffset"),
        )
    })
}

#[tauri::command]
#[specta::specta]
pub async fn sales_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
    utc_offset_minutes: i32,
) -> Result<sales::SalesReportDto, CommandError> {
    let period = Period::new(&from, &to)?;
    offset(utc_offset_minutes)?;
    let conn = state.lock_db()?;
    sales::build(&conn, period)
}

#[tauri::command]
#[specta::specta]
pub async fn purchasing_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
    utc_offset_minutes: i32,
) -> Result<purchasing::PurchasingReportDto, CommandError> {
    let period = Period::new(&from, &to)?;
    offset(utc_offset_minutes)?;
    let conn = state.lock_db()?;
    purchasing::build(&conn, period)
}

#[tauri::command]
#[specta::specta]
pub async fn stock_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
    utc_offset_minutes: i32,
) -> Result<stock::StockReportDto, CommandError> {
    let period = Period::new(&from, &to)?;
    let offset = offset(utc_offset_minutes)?;
    let conn = state.lock_db()?;
    stock::build(&conn, period, offset)
}

#[tauri::command]
#[specta::specta]
pub async fn profit_loss_report(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> Result<financial::ProfitLossReportDto, CommandError> {
    let period = Period::new(&from, &to)?;
    let conn = state.lock_db()?;
    financial::profit_loss(&conn, period)
}

#[tauri::command]
#[specta::specta]
pub async fn balance_sheet_report(
    state: State<'_, AppState>,
    as_of: String,
) -> Result<financial::BalanceSheetReportDto, CommandError> {
    let as_of = date(&as_of, "asOf")?;
    let conn = state.lock_db()?;
    financial::balance_sheet(&conn, as_of)
}
