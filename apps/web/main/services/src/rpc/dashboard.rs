//! dashboard commands.

use super::{Actor, DashboardOverviewArgs};
use crate::services::{
    audit,
    dashboard::{self, DashboardOverview},
};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn dashboard_overview(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DashboardOverviewArgs,
    clock: &dyn Clock,
) -> Result<DashboardOverview, CommandError> {
    let audit = audit(actor, clock)?;
    dashboard::overview(tx, clock, &audit, args.utc_offset_minutes)
}
