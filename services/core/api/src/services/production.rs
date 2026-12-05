//! What Studio tells the ERP: the wristband and project facts it keeps in the
//! studio directory (the reservation follows them), and the sheets each
//! Generate run takes from stock.

use kemxtri_inventory::{Inventory, InventoryError, SheetsTaken};
use kemxtri_kernel::{clock::Clock, message::Message};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_studio_directory::{
    ExportRunRow, ProductionRun, ProjectRow, StudioDirectory, WristbandRow,
};

use super::{
    ledger::{self, Ctx},
    stock,
};

pub struct ExportRunFacts {
    pub id: String,
    pub scope: String,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
    pub generated_at_ms: i64,
}

pub struct WristbandFacts {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub material: String,
    pub quantity: u32,
    pub printed_last_row: Option<u32>,
    pub export_locked: bool,
    pub status: String,
    pub issued_codes: u32,
    /// Every export run of the wristband on Studio's PC (upserted by id).
    pub export_runs: Vec<ExportRunFacts>,
}

/// Stores a wristband's facts and recomputes its reservation, in one
/// transaction. The project must be known (see [`project_facts`]).
pub fn wristband_facts(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    facts: WristbandFacts,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    if directory.project(&facts.project_id)?.is_none() {
        return Err(CommandError::not_found(Message::new(
            "error.studio.projectUnknown",
        )));
    }
    if !(1..=100_000).contains(&facts.quantity)
        || !matches!(
            facts.status.as_str(),
            "in_progress" | "ready_to_export" | "exported"
        )
    {
        return Err(CommandError::validation(
            "quantity",
            Message::new("error.rpc.invalidArguments"),
        ));
    }
    let now = clock.now_unix_ms();
    directory.upsert_wristband(&WristbandRow {
        id: facts.id.clone(),
        project_id: facts.project_id.clone(),
        name: facts.name,
        material: facts.material,
        quantity: facts.quantity,
        printed_last_row: facts.printed_last_row,
        export_locked: facts.export_locked,
        status: facts.status,
        issued_codes: facts.issued_codes,
        updated_at_ms: now,
    })?;
    for run in facts.export_runs {
        if !directory.upsert_export_run(&ExportRunRow {
            id: run.id,
            wristband_id: facts.id.clone(),
            project_id: facts.project_id.clone(),
            scope: run.scope,
            first_row: run.first_row,
            last_row: run.last_row,
            first_sheet: run.first_sheet,
            last_sheet: run.last_sheet,
            generated_at_ms: run.generated_at_ms,
        })? {
            return Err(CommandError::conflict(
                "exportRuns",
                Message::new("error.rpc.invalidArguments"),
            ));
        }
    }
    stock::sync_reservation(tx, clock, audit, &facts.id)
}

pub fn project_facts(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    project: ProjectRow,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    // Links to a customer or a Sales Order are the ERP's; Studio's facts
    // never clear them.
    let existing = directory.project(&project.id)?;
    let project = ProjectRow {
        customer_id: existing
            .as_ref()
            .and_then(|row| row.customer_id.clone())
            .or(project.customer_id),
        sales_order_id: existing
            .and_then(|row| row.sales_order_id)
            .or(project.sales_order_id),
        updated_at_ms: clock.now_unix_ms(),
        ..project
    };
    directory.upsert_project(&project)?;
    Ok(())
}

/// A wristband or a whole project was deleted: forget it and free its sheets.
pub fn delete_facts(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: Option<&str>,
    project_id: Option<&str>,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    if let Some(id) = wristband_id {
        stock::release_reservation(tx, clock, audit, id)?;
        directory.delete_wristband(id)?;
    }
    if let Some(id) = project_id {
        for wristband in directory
            .wristbands()?
            .into_iter()
            .filter(|wristband| wristband.project_id == id)
        {
            stock::release_reservation(tx, clock, audit, &wristband.id)?;
        }
        directory.delete_project(id)?;
    }
    Ok(())
}

/// Takes `sheets` of `material` for a Generate run and books the production
/// journal, once per `run_key` (a retry answers as the first call did).
/// Short stock refuses with today's `error.inventory.insufficientStock`.
/// Returns whether any sheets were taken (`false` for materials not stocked
/// in sheets).
#[allow(clippy::too_many_arguments)]
pub fn take(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: &str,
    material: &str,
    sheets: u32,
    reference: &str,
    run_key: &str,
) -> Result<bool, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_run(run_key)?;
    if let Some(run) = directory.production_run(run_key)? {
        if run.returned {
            return Err(CommandError::conflict(
                "runKey",
                Message::new("error.studio.runReturned"),
            ));
        }
        return Ok(run.item_id.is_some());
    }
    let taken = Inventory::new(tx, clock, audit).consume_sheets(
        material,
        sheets,
        reference,
        wristband_id,
    )?;
    if let Some(taken) = &taken {
        ledger::production(&Ctx::new(tx, clock, audit), taken, reference)?;
    }
    directory.insert_production_run(&ProductionRun {
        run_key: run_key.to_owned(),
        wristband_id: wristband_id.to_owned(),
        material: material.to_owned(),
        sheets,
        reference: taken.as_ref().map_or_else(
            || reference.to_owned(),
            |taken| taken.reference().to_owned(),
        ),
        item_id: taken.as_ref().map(SheetsTaken::item_id),
        movement_id: taken.as_ref().map(|taken| taken.movement_id().to_owned()),
        value_sen: taken.as_ref().map_or(0, SheetsTaken::value_sen),
        returned: false,
        held: false,
        printed_at_ms: None,
        held_reason: None,
    })?;
    Ok(taken.is_some())
}

/// What a production event did.
pub struct EventOutcome {
    /// The stock was short: nothing was taken, the run waits for an Owner.
    pub held: bool,
}

/// A run Studio printed offline, reported afterwards (idempotent on
/// `run_key`). It consumes the sheets and books the production journal like
/// [`take`]; when Console moved the stock meanwhile and too few are left, the
/// event is still recorded, as held, instead of being refused: the paper is
/// printed, so the books must hear of it.
#[allow(clippy::too_many_arguments)]
pub fn event(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: &str,
    material: &str,
    sheets: u32,
    reference: &str,
    run_key: &str,
    printed_at_ms: i64,
) -> Result<EventOutcome, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_run(run_key)?;
    if let Some(run) = directory.production_run(run_key)? {
        if run.returned {
            return Err(CommandError::conflict(
                "runKey",
                Message::new("error.studio.runReturned"),
            ));
        }
        return Ok(EventOutcome { held: run.held });
    }
    let mut run = ProductionRun {
        run_key: run_key.to_owned(),
        wristband_id: wristband_id.to_owned(),
        material: material.to_owned(),
        sheets,
        reference: reference.to_owned(),
        item_id: None,
        movement_id: None,
        value_sen: 0,
        returned: false,
        held: false,
        printed_at_ms: Some(printed_at_ms),
        held_reason: None,
    };
    match Inventory::new(tx, clock, audit).consume_sheets(material, sheets, reference, wristband_id)
    {
        Ok(taken) => {
            if let Some(taken) = &taken {
                ledger::production(&Ctx::new(tx, clock, audit), taken, reference)?;
                run.reference = taken.reference().to_owned();
                run.item_id = Some(taken.item_id());
                run.movement_id = Some(taken.movement_id().to_owned());
                run.value_sen = taken.value_sen();
            }
        }
        Err(InventoryError::ShortStock { .. }) => {
            run.held = true;
            run.held_reason = Some("error.inventory.insufficientStock".to_owned());
        }
        Err(error) => return Err(error.into()),
    }
    let held = run.held;
    directory.insert_production_run(&run)?;
    Ok(EventOutcome { held })
}

/// An Owner books a held run once stock has been received: the sheets are
/// taken now and the production journal is written.
pub fn book_held(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    run_key: &str,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_run(run_key)?;
    let mut run = directory
        .production_run(run_key)?
        .filter(|run| run.held)
        .ok_or_else(|| CommandError::not_found(Message::new("error.studio.notHeld")))?;
    let taken = Inventory::new(tx, clock, audit).consume_sheets(
        &run.material,
        run.sheets,
        &run.reference,
        &run.wristband_id,
    )?;
    if let Some(taken) = &taken {
        ledger::production(&Ctx::new(tx, clock, audit), taken, &run.reference)?;
        run.reference = taken.reference().to_owned();
        run.item_id = Some(taken.item_id());
        run.movement_id = Some(taken.movement_id().to_owned());
        run.value_sen = taken.value_sen();
    }
    directory.mark_production_booked(&run)?;
    Ok(())
}

/// The runs waiting for an Owner, oldest first.
pub fn held(tx: &Tx<'_>, audit: &Audit) -> Result<Vec<ProductionRun>, CommandError> {
    Ok(StudioDirectory::new(tx, audit).held_runs()?)
}

/// What the server reserves for a wristband (the limit of offline printing).
pub struct Reservation {
    pub wristband_id: String,
    pub material: String,
    pub sheets: u32,
    /// The material is a sheet item of Material; otherwise nothing is
    /// followed and printing offline is not limited.
    pub tracked: bool,
}

pub fn reservations(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_ids: &[String],
) -> Result<Vec<Reservation>, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    let inventory = Inventory::new(tx, clock, audit);
    let mut found = Vec::new();
    for id in wristband_ids {
        let Some(wristband) = directory.wristband(id)? else {
            continue;
        };
        let reserved = inventory.reserved_sheets(id, &wristband.material)?;
        found.push(Reservation {
            wristband_id: id.clone(),
            material: wristband.material,
            sheets: reserved.unwrap_or(0),
            tracked: reserved.is_some(),
        });
    }
    Ok(found)
}

/// Gives the sheets of a run back (its files never appeared). Repeating it,
/// or returning a run that took nothing, changes nothing.
pub fn give_back(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    run_key: &str,
) -> Result<(), CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    directory.guard_run(run_key)?;
    let Some(run) = directory.production_run(run_key)? else {
        // The take may still be on its way (a request that timed out): record
        // the return, so that take is refused when it arrives.
        directory.insert_returned_tombstone(run_key)?;
        return Ok(());
    };
    if run.returned {
        return Ok(());
    }
    if let (Some(item), Some(movement)) = (run.item_id.as_deref(), run.movement_id.clone()) {
        let taken =
            SheetsTaken::from_parts(item, movement, run.sheets, run.value_sen, run.reference)
                .ok_or_else(|| CommandError::database("A stored production run is damaged."))?;
        Inventory::new(tx, clock, audit).return_sheets(&taken, &run.wristband_id)?;
        ledger::production_returned(&Ctx::new(tx, clock, audit), &taken)?;
    }
    directory.mark_production_returned(run_key)?;
    Ok(())
}
