//! finance commands.

use super::{
    Actor, AddFinanceAccountArgs, AddFinanceBankAccountArgs, CreateFinanceEntryArgs,
    CreateFinanceExpenseArgs, CreateFinanceTransferArgs, DeleteFinanceAccountArgs,
    DeleteFinanceEntryArgs, DeleteFinanceExpenseArgs, FinanceEntryForSourceArgs,
    GetFinanceEntryArgs, GetFinanceExpenseArgs, GetFinanceStatementArgs, ListFinanceAccountsArgs,
    ListFinanceCashBankAccountsArgs, ListFinanceEntriesArgs, ListFinanceExpensesArgs,
    ListFinanceTransfersArgs, PostFinanceEntryArgs, PostFinanceExpenseArgs,
    PostInventoryOpeningArgs, ReverseFinanceEntryArgs, SaveFinanceEntryArgs,
    SaveFinanceExpenseArgs, SetFinanceAccountActiveArgs, SetFinanceOpeningBalanceArgs,
    UpdateFinanceAccountArgs, VoidFinanceExpenseArgs, VoidFinanceTransferArgs,
};
use crate::services::{
    audit, finance as service,
    ledger::{self, Ctx},
    sales,
};
use kemxtri_finance::{
    AccountDto, CashBankAccountDto, EntryDto, EntrySummaryDto, ExpenseDto, Finance, StatementDto,
    TransferDto,
};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn list_finance_accounts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListFinanceAccountsArgs,
    clock: &dyn Clock,
) -> Result<Vec<AccountDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).list_accounts()?)
}

pub(super) fn add_finance_account(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: AddFinanceAccountArgs,
    clock: &dyn Clock,
) -> Result<AccountDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).add_account(args.input)?)
}

pub(super) fn update_finance_account(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: UpdateFinanceAccountArgs,
    clock: &dyn Clock,
) -> Result<AccountDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).update_account(&args.id, args.input)?)
}

pub(super) fn set_finance_account_active(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SetFinanceAccountActiveArgs,
    clock: &dyn Clock,
) -> Result<AccountDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).set_account_active(&args.id, args.active)?)
}

pub(super) fn delete_finance_account(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteFinanceAccountArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).delete_account(&args.id)?)
}

pub(super) fn add_finance_bank_account(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: AddFinanceBankAccountArgs,
    clock: &dyn Clock,
) -> Result<AccountDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).add_bank_account(&args.name)?)
}

pub(super) fn list_finance_entries(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ListFinanceEntriesArgs,
    clock: &dyn Clock,
) -> Result<Vec<EntrySummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).list_entries(&args.filter)?)
}

pub(super) fn get_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<EntryDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).get_entry(&args.id)?)
}

pub(super) fn finance_entry_for_source(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: FinanceEntryForSourceArgs,
    clock: &dyn Clock,
) -> Result<Option<EntrySummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).entry_for_source(&args.source, &args.source_id)?)
}

pub(super) fn post_inventory_opening(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PostInventoryOpeningArgs,
    clock: &dyn Clock,
) -> Result<Option<String>, CommandError> {
    let audit = audit(actor, clock)?;
    let date = sales::today(clock, args.utc_offset_minutes)?;
    ledger::inventory_opening(&Ctx::new(tx, clock, &audit), &date, args.utc_offset_minutes)
}

pub(super) fn create_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreateFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<EntrySummaryDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes).create_entry(&args.date)?)
}

pub(super) fn save_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SaveFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).save_entry(&args.id, args.input)?)
}

pub(super) fn delete_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).delete_entry(&args.id)?)
}

pub(super) fn post_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PostFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    let finance = Finance::new(tx, clock, &audit, 0);
    finance.save_entry(&args.id, args.input)?;
    Ok(finance.post_entry_by_id(&args.id)?)
}

pub(super) fn reverse_finance_entry(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ReverseFinanceEntryArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes)
        .reverse_entry(&args.id, &args.date)?)
}

pub(super) fn list_finance_cash_bank_accounts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListFinanceCashBankAccountsArgs,
    clock: &dyn Clock,
) -> Result<Vec<CashBankAccountDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).cash_bank_accounts()?)
}

pub(super) fn set_finance_opening_balance(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SetFinanceOpeningBalanceArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(
        Finance::new(tx, clock, &audit, args.utc_offset_minutes).set_opening_balance(
            &args.id,
            &args.date,
            &args.amount_sen,
        )?,
    )
}

pub(super) fn list_finance_transfers(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListFinanceTransfersArgs,
    clock: &dyn Clock,
) -> Result<Vec<TransferDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).list_transfers()?)
}

pub(super) fn create_finance_transfer(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreateFinanceTransferArgs,
    clock: &dyn Clock,
) -> Result<TransferDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes).create_transfer(args.input)?)
}

pub(super) fn void_finance_transfer(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: VoidFinanceTransferArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes)
        .void_transfer(&args.id, &args.date)?)
}

pub(super) fn get_finance_statement(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetFinanceStatementArgs,
    clock: &dyn Clock,
) -> Result<StatementDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).statement(&args.account_id, &args.dates)?)
}

pub(super) fn list_finance_expenses(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListFinanceExpensesArgs,
    clock: &dyn Clock,
) -> Result<Vec<ExpenseDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).list_expenses()?)
}

pub(super) fn get_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<ExpenseDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).get_expense(&args.id)?)
}

pub(super) fn create_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreateFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<ExpenseDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes).create_expense(&args.date)?)
}

pub(super) fn save_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SaveFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::save_expense(
        tx,
        clock,
        &audit,
        &args.id,
        args.input,
        args.supplier_id.as_deref(),
    )
}

pub(super) fn delete_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, 0).delete_expense(&args.id)?)
}

pub(super) fn post_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PostFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    service::save_expense(
        tx,
        clock,
        &audit,
        &args.id,
        args.input,
        args.supplier_id.as_deref(),
    )?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes).post_expense(&args.id)?)
}

pub(super) fn void_finance_expense(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: VoidFinanceExpenseArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Finance::new(tx, clock, &audit, args.utc_offset_minutes)
        .void_expense(&args.id, &args.date)?)
}
