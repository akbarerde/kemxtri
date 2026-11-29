//! Finance commands. Numbered operations receive the UI's local time offset.

use kemxtri_finance::{
    AccountDto, AccountInput, CashBankAccountDto, DateRange, EntryDto, EntrySummaryDto, ExpenseDto,
    ExpenseInput, Finance, FinanceError, JournalFilter, JournalInput, StatementDto, TransferDto,
    TransferInput,
};
use kemxtri_kernel::clock::SystemClock;
use tauri::State;

use crate::{error::CommandError, state::AppState, workflows};

fn with_finance<T>(
    state: &AppState,
    utc_offset_minutes: i32,
    f: impl FnOnce(&Finance<'_>) -> Result<T, FinanceError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    Ok(f(&Finance::new(&conn, &SystemClock, utc_offset_minutes))?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_finance_accounts(
    state: State<'_, AppState>,
) -> Result<Vec<AccountDto>, CommandError> {
    with_finance(&state, 0, |finance| finance.list_accounts())
}

#[tauri::command]
#[specta::specta]
pub async fn add_finance_account(
    state: State<'_, AppState>,
    input: AccountInput,
) -> Result<AccountDto, CommandError> {
    with_finance(&state, 0, |finance| finance.add_account(input))
}

#[tauri::command]
#[specta::specta]
pub async fn update_finance_account(
    state: State<'_, AppState>,
    id: String,
    input: AccountInput,
) -> Result<AccountDto, CommandError> {
    with_finance(&state, 0, |finance| finance.update_account(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn set_finance_account_active(
    state: State<'_, AppState>,
    id: String,
    active: bool,
) -> Result<AccountDto, CommandError> {
    with_finance(&state, 0, |finance| finance.set_account_active(&id, active))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_finance_account(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_finance(&state, 0, |finance| finance.delete_account(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn add_finance_bank_account(
    state: State<'_, AppState>,
    name: String,
) -> Result<AccountDto, CommandError> {
    with_finance(&state, 0, |finance| finance.add_bank_account(&name))
}

#[tauri::command]
#[specta::specta]
pub async fn list_finance_entries(
    state: State<'_, AppState>,
    filter: JournalFilter,
) -> Result<Vec<EntrySummaryDto>, CommandError> {
    with_finance(&state, 0, |finance| finance.list_entries(&filter))
}

#[tauri::command]
#[specta::specta]
pub async fn get_finance_entry(
    state: State<'_, AppState>,
    id: String,
) -> Result<EntryDto, CommandError> {
    with_finance(&state, 0, |finance| finance.get_entry(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn finance_entry_for_source(
    state: State<'_, AppState>,
    source: String,
    source_id: String,
) -> Result<Option<EntrySummaryDto>, CommandError> {
    with_finance(&state, 0, |finance| {
        finance.entry_for_source(&source, &source_id)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn post_inventory_opening(
    state: State<'_, AppState>,
    utc_offset_minutes: i32,
) -> Result<Option<String>, CommandError> {
    let date = workflows::sales::today(utc_offset_minutes)?;
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let entry = workflows::ledger::inventory_opening(&tx, &date, utc_offset_minutes)?;
    tx.commit()?;
    Ok(entry)
}

#[tauri::command]
#[specta::specta]
pub async fn create_finance_entry(
    state: State<'_, AppState>,
    date: String,
    utc_offset_minutes: i32,
) -> Result<EntrySummaryDto, CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.create_entry(&date)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn save_finance_entry(
    state: State<'_, AppState>,
    id: String,
    input: JournalInput,
) -> Result<(), CommandError> {
    with_finance(&state, 0, |finance| finance.save_entry(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_finance_entry(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_finance(&state, 0, |finance| finance.delete_entry(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn post_finance_entry(
    state: State<'_, AppState>,
    id: String,
    input: JournalInput,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let finance = Finance::new(&tx, &SystemClock, 0);
    finance.save_entry(&id, input)?;
    finance.post_entry_by_id(&id)?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn reverse_finance_entry(
    state: State<'_, AppState>,
    id: String,
    date: String,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.reverse_entry(&id, &date)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn list_finance_cash_bank_accounts(
    state: State<'_, AppState>,
) -> Result<Vec<CashBankAccountDto>, CommandError> {
    with_finance(&state, 0, |finance| finance.cash_bank_accounts())
}

#[tauri::command]
#[specta::specta]
pub async fn set_finance_opening_balance(
    state: State<'_, AppState>,
    id: String,
    date: String,
    amount_sen: String,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.set_opening_balance(&id, &date, &amount_sen)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn list_finance_transfers(
    state: State<'_, AppState>,
) -> Result<Vec<TransferDto>, CommandError> {
    with_finance(&state, 0, |finance| finance.list_transfers())
}

#[tauri::command]
#[specta::specta]
pub async fn create_finance_transfer(
    state: State<'_, AppState>,
    input: TransferInput,
    utc_offset_minutes: i32,
) -> Result<TransferDto, CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.create_transfer(input)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn void_finance_transfer(
    state: State<'_, AppState>,
    id: String,
    date: String,
    utc_offset_minutes: i32,
) -> Result<(), CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.void_transfer(&id, &date)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn get_finance_statement(
    state: State<'_, AppState>,
    account_id: String,
    dates: DateRange,
) -> Result<StatementDto, CommandError> {
    with_finance(&state, 0, |finance| finance.statement(&account_id, &dates))
}

#[tauri::command]
#[specta::specta]
pub async fn list_finance_expenses(
    state: State<'_, AppState>,
) -> Result<Vec<ExpenseDto>, CommandError> {
    with_finance(&state, 0, |finance| finance.list_expenses())
}

#[tauri::command]
#[specta::specta]
pub async fn get_finance_expense(
    state: State<'_, AppState>,
    id: String,
) -> Result<ExpenseDto, CommandError> {
    with_finance(&state, 0, |finance| finance.get_expense(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn create_finance_expense(
    state: State<'_, AppState>,
    date: String,
    utc_offset_minutes: i32,
) -> Result<ExpenseDto, CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.create_expense(&date)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn save_finance_expense(
    state: State<'_, AppState>,
    id: String,
    input: ExpenseInput,
    supplier_id: Option<String>,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    workflows::finance::save_expense(&tx, &id, input, supplier_id.as_deref())?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn delete_finance_expense(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_finance(&state, 0, |finance| finance.delete_expense(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn post_finance_expense(
    state: State<'_, AppState>,
    id: String,
    input: ExpenseInput,
    supplier_id: Option<String>,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    workflows::finance::save_expense(&tx, &id, input, supplier_id.as_deref())?;
    let entry_id = Finance::new(&tx, &SystemClock, utc_offset_minutes).post_expense(&id)?;
    tx.commit()?;
    Ok(entry_id)
}

#[tauri::command]
#[specta::specta]
pub async fn void_finance_expense(
    state: State<'_, AppState>,
    id: String,
    date: String,
    utc_offset_minutes: i32,
) -> Result<(), CommandError> {
    with_finance(&state, utc_offset_minutes, |finance| {
        finance.void_expense(&id, &date)
    })
}
