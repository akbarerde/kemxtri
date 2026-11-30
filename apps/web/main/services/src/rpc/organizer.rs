//! organizer commands.

use super::{
    Actor, OrganizerPriceDraftArgs, PublishOrganizerPricesArgs, SaveOrganizerPriceDraftArgs,
};
use crate::services::{
    audit,
    organizer::{self as service, OrganizerPriceDraftDto},
};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn organizer_price_draft(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: OrganizerPriceDraftArgs,
    clock: &dyn Clock,
) -> Result<OrganizerPriceDraftDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::price_draft(tx, clock, &audit)
}

pub(super) fn save_organizer_price_draft(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SaveOrganizerPriceDraftArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::save_draft(tx, clock, &audit, args.table, args.expected_revision)
}

pub(super) fn publish_organizer_prices(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PublishOrganizerPricesArgs,
    clock: &dyn Clock,
) -> Result<u32, CommandError> {
    let audit = audit(actor, clock)?;
    service::publish(tx, clock, &audit, args.table, args.expected_revision)
}
