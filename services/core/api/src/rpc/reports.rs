//! reports commands.

use super::{
    Actor, BalanceSheetReportArgs, ProfitLossReportArgs, PurchasingReportArgs, SalesReportArgs,
    StockReportArgs,
};
use crate::services::{
    audit,
    reports::{Period, date, financial, offset, purchasing, sales, stock},
};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn sales_report(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesReportArgs,
    clock: &dyn Clock,
) -> Result<sales::SalesReportDto, CommandError> {
    let audit = audit(actor, clock)?;
    let period = Period::new(&args.from, &args.to)?;
    offset(args.utc_offset_minutes)?;
    sales::build(tx, clock, &audit, period)
}

pub(super) fn purchasing_report(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PurchasingReportArgs,
    clock: &dyn Clock,
) -> Result<purchasing::PurchasingReportDto, CommandError> {
    let audit = audit(actor, clock)?;
    let period = Period::new(&args.from, &args.to)?;
    offset(args.utc_offset_minutes)?;
    purchasing::build(tx, clock, &audit, period)
}

pub(super) fn stock_report(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StockReportArgs,
    clock: &dyn Clock,
) -> Result<stock::StockReportDto, CommandError> {
    let audit = audit(actor, clock)?;
    let period = Period::new(&args.from, &args.to)?;
    let offset = offset(args.utc_offset_minutes)?;
    stock::build(tx, clock, &audit, period, offset)
}

pub(super) fn profit_loss_report(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ProfitLossReportArgs,
    clock: &dyn Clock,
) -> Result<financial::ProfitLossReportDto, CommandError> {
    let audit = audit(actor, clock)?;
    let period = Period::new(&args.from, &args.to)?;
    financial::profit_loss(tx, clock, &audit, period)
}

pub(super) fn balance_sheet_report(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: BalanceSheetReportArgs,
    clock: &dyn Clock,
) -> Result<financial::BalanceSheetReportDto, CommandError> {
    let audit = audit(actor, clock)?;
    let as_of = date(&args.as_of, "asOf")?;
    financial::balance_sheet(tx, clock, &audit, as_of)
}
