use kemxtri_finance::{AccountRole, AccountTotal, AccountType, Finance};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use serde::Serialize;
use time::Date;

use super::Period;

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FinancialReportAccount {
    id: String,
    code: String,
    name: String,
    role: Option<AccountRole>,
    balance_sen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FinancialReportSection {
    accounts: Vec<FinancialReportAccount>,
    total_sen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProfitLossReportDto {
    revenue: FinancialReportSection,
    cost_of_goods: FinancialReportSection,
    gross_profit_sen: String,
    expenses: FinancialReportSection,
    net_profit_sen: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheetReportDto {
    assets: FinancialReportSection,
    liabilities: FinancialReportSection,
    equity: FinancialReportSection,
    prior_years_profit_sen: String,
    current_year_profit_sen: String,
    total_assets_sen: String,
    total_liabilities_equity_sen: String,
    difference_sen: String,
    balanced: bool,
}

#[derive(Default)]
struct Section {
    accounts: Vec<FinancialReportAccount>,
    total: i128,
}

impl Section {
    fn add(&mut self, row: AccountTotal, balance: i128) {
        if balance == 0 && row.debit_sen == 0 && row.credit_sen == 0 {
            return;
        }
        self.total += balance;
        let account = row.account;
        self.accounts.push(FinancialReportAccount {
            id: account.id,
            code: account.code,
            name: account.name,
            role: account.role,
            balance_sen: balance.to_string(),
        });
    }

    fn dto(self) -> FinancialReportSection {
        FinancialReportSection {
            accounts: self.accounts,
            total_sen: self.total.to_string(),
        }
    }
}

fn net_debit(row: &AccountTotal) -> i128 {
    i128::from(row.debit_sen) - i128::from(row.credit_sen)
}

fn profit(totals: &[AccountTotal]) -> i128 {
    totals
        .iter()
        .filter(|row| {
            matches!(
                row.account.account_type,
                AccountType::Revenue | AccountType::Expense
            )
        })
        .map(|row| -net_debit(row))
        .sum()
}

pub fn profit_loss(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    period: Period,
) -> Result<ProfitLossReportDto, CommandError> {
    let finance = Finance::new(tx, clock, audit, 0);
    let totals = finance.account_totals(Some(&period.from.to_string()), &period.to.to_string())?;
    let mut revenue = Section::default();
    let mut cost_of_goods = Section::default();
    let mut expenses = Section::default();
    for row in totals {
        let net = net_debit(&row);
        match row.account.account_type {
            AccountType::Revenue => revenue.add(row, -net),
            AccountType::Expense if row.account.role == Some(AccountRole::Cogs) => {
                cost_of_goods.add(row, net);
            }
            AccountType::Expense => expenses.add(row, net),
            _ => {}
        }
    }
    let gross = revenue.total - cost_of_goods.total;
    let net = gross - expenses.total;
    Ok(ProfitLossReportDto {
        revenue: revenue.dto(),
        cost_of_goods: cost_of_goods.dto(),
        gross_profit_sen: gross.to_string(),
        expenses: expenses.dto(),
        net_profit_sen: net.to_string(),
    })
}

pub fn balance_sheet(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    as_of: Date,
) -> Result<BalanceSheetReportDto, CommandError> {
    let finance = Finance::new(tx, clock, audit, 0);
    let start_of_year = format!("{:04}-01-01", as_of.year());
    let end = as_of.to_string();
    let totals = finance.account_totals(None, &end)?;
    let current = profit(&finance.account_totals(Some(&start_of_year), &end)?);
    let prior = profit(&totals) - current;
    let mut assets = Section::default();
    let mut liabilities = Section::default();
    let mut equity = Section::default();
    for row in totals {
        let net = net_debit(&row);
        // The sign is relative to the section, so a credit on a contra asset
        // or a debit on a contra equity account reduces that section.
        match row.account.account_type {
            AccountType::Asset => assets.add(row, net),
            AccountType::Liability => liabilities.add(row, -net),
            AccountType::Equity => {
                let retained = if row.account.role == Some(AccountRole::RetainedEarnings) {
                    prior
                } else {
                    0
                };
                equity.add(row, -net + retained);
            }
            _ => {}
        }
    }
    equity.total += current;
    let total_assets = assets.total;
    let total_liabilities_equity = liabilities.total + equity.total;
    let difference = total_assets - total_liabilities_equity;
    Ok(BalanceSheetReportDto {
        assets: assets.dto(),
        liabilities: liabilities.dto(),
        equity: equity.dto(),
        prior_years_profit_sen: prior.to_string(),
        current_year_profit_sen: current.to_string(),
        total_assets_sen: total_assets.to_string(),
        total_liabilities_equity_sen: total_liabilities_equity.to_string(),
        difference_sen: difference.to_string(),
        balanced: difference == 0,
    })
}
