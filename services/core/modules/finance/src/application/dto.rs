//! Money crosses IPC as decimal strings of integer sen to preserve exactness in JavaScript.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NormalBalance {
    Debit,
    Credit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AccountRole {
    Cash,
    Bank,
    Receivable,
    Inventory,
    VatIn,
    Payable,
    UnbilledPayable,
    VatOut,
    OwnerEquity,
    RetainedEarnings,
    OpeningBalance,
    Sales,
    Cogs,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountInput {
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub normal_balance: Option<NormalBalance>,
    pub parent_id: Option<String>,
    pub cash_bank: bool,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccountDto {
    pub id: String,
    pub code: String,
    pub name: String,
    pub account_type: AccountType,
    pub normal_balance: NormalBalance,
    pub parent_id: Option<String>,
    pub cash_bank: bool,
    pub active: bool,
    pub role: Option<AccountRole>,
    pub has_children: bool,
    pub has_postings: bool,
    pub balance_sen: String,
    pub version: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EntryStatus {
    Draft,
    Posted,
    Reversed,
}

#[derive(Debug, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DateRange {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Default, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JournalFilter {
    pub dates: DateRange,
    pub status: Option<EntryStatus>,
    pub source: Option<String>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntrySummaryDto {
    pub id: String,
    pub number: String,
    pub date: String,
    pub memo: String,
    pub source: String,
    pub source_id: Option<String>,
    pub status: EntryStatus,
    pub reversal_of: Option<String>,
    pub version: f64,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntryDto {
    pub entry: EntrySummaryDto,
    pub lines: Vec<EntryLineDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EntryLineDto {
    pub account_id: Option<String>,
    pub debit_sen: String,
    pub credit_sen: String,
    pub memo: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JournalInput {
    pub date: String,
    pub memo: String,
    pub lines: Vec<JournalLineInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JournalLineInput {
    pub account_id: String,
    pub debit_sen: String,
    pub credit_sen: String,
    pub memo: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CashBankAccountDto {
    pub account: AccountDto,
    pub opening: Option<OpeningBalanceDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpeningBalanceDto {
    pub date: String,
    pub amount_sen: String,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferInput {
    pub date: String,
    pub from_account_id: String,
    pub to_account_id: String,
    pub amount_sen: String,
    pub memo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TransferStatus {
    Posted,
    Void,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferDto {
    pub id: String,
    pub number: String,
    pub date: String,
    pub from_account_id: String,
    pub to_account_id: String,
    pub amount_sen: String,
    pub memo: String,
    pub entry_id: String,
    pub status: TransferStatus,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementDto {
    pub account: AccountDto,
    pub brought_forward_sen: String,
    pub closing_sen: String,
    pub lines: Vec<StatementLineDto>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StatementLineDto {
    pub entry_id: String,
    pub number: String,
    pub date: String,
    pub memo: String,
    pub debit_sen: String,
    pub credit_sen: String,
    pub balance_sen: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseStatus {
    Draft,
    Posted,
    Void,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseInput {
    pub date: String,
    pub expense_account_id: Option<String>,
    pub paid_from_id: Option<String>,
    pub amount_sen: String,
    pub vat_bp: Option<u32>,
    pub reference: String,
    pub notes: String,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseSupplier {
    pub id: String,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseDto {
    pub id: String,
    pub number: String,
    pub status: ExpenseStatus,
    pub date: String,
    pub expense_account_id: Option<String>,
    pub paid_from_id: Option<String>,
    pub amount_sen: String,
    pub vat_bp: Option<u32>,
    pub tax_sen: String,
    pub total_sen: String,
    pub supplier: Option<ExpenseSupplier>,
    pub reference: String,
    pub notes: String,
    pub entry_id: Option<String>,
    pub version: f64,
}
