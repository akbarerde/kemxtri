//! Customer and supplier commands.

use kemxtri_kernel::clock::Clock;
use kemxtri_partners::{PartnerDto, Partners};
use kemxtri_postgres::{Tx, error::CommandError};

use super::{
    Actor, AddPartnerArgs, DeletePartnersArgs, ListPartnersArgs, NextPartnerCodeArgs,
    SetPartnerActiveArgs, UpdatePartnerArgs,
};
use crate::services::{self, audit};

pub(super) fn list_partners(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ListPartnersArgs,
    clock: &dyn Clock,
) -> Result<Vec<PartnerDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Partners::new(tx, clock, &audit).list(args.kind)?)
}

pub(super) fn next_partner_code(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: NextPartnerCodeArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Partners::new(tx, clock, &audit).next_code(args.kind)?)
}

pub(super) fn add_partner(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: AddPartnerArgs,
    clock: &dyn Clock,
) -> Result<PartnerDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Partners::new(tx, clock, &audit).add(args.kind, args.input)?)
}

pub(super) fn update_partner(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: UpdatePartnerArgs,
    clock: &dyn Clock,
) -> Result<PartnerDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Partners::new(tx, clock, &audit).update(&args.id, args.input)?)
}

pub(super) fn set_partner_active(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SetPartnerActiveArgs,
    clock: &dyn Clock,
) -> Result<PartnerDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Partners::new(tx, clock, &audit).set_active(&args.id, args.active)?)
}

pub(super) fn delete_partners(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeletePartnersArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    services::partners::delete(tx, clock, &audit, &args.ids)
}
