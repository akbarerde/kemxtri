//! Wristband settings that span modules: created data follows the
//! quantity, imported data sets it, and a locked (exported) wristband keeps
//! its print settings.

use kemxtri_dataset::{Datasets, DatasetsError};
use kemxtri_inventory::Inventory;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};
use rusqlite::Transaction;

use crate::error::CommandError;
use crate::state::AppState;

pub fn create(
    state: &AppState,
    project_id: &str,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let wristband = Projects::new(&conn, &SystemClock).add_wristband(project_id, input)?;
    sync_stock(&tx, None, &wristband)?;
    tx.commit()?;
    Ok(wristband)
}

pub(super) fn sync_stock(
    tx: &Transaction<'_>,
    before: Option<&WristbandDto>,
    after: &WristbandDto,
) -> Result<(), CommandError> {
    Inventory::sync_wristband_stock(
        tx,
        &SystemClock,
        &after.id,
        before.map(|wristband| (wristband.material.as_str(), wristband.quantity)),
        (&after.material, after.quantity),
        &format!("Wristband · {}", after.name),
    )?;
    Ok(())
}

/// Saves the wristband's details, in one transaction:
///
/// - while locked, the security cut can't change and the quantity can only
///   grow;
/// - a new quantity resizes created data (imported data sets the quantity
///   itself, so a different one is refused).
pub fn update(
    state: &AppState,
    id: &str,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    if datasets.is_locked(id)? && input.security_cut != current.security_cut {
        return Err(DatasetsError::Locked {
            what: "security cut",
        }
        .into());
    }
    // Saved first, so the projects module checks the quantity's range
    // before the data grows; the transaction undoes it if resizing fails.
    let updated = projects.update_wristband(id, input)?;
    if current.material.to_lowercase() != updated.material.to_lowercase()
        && datasets.is_export_locked(id)?
    {
        return Err(DatasetsError::Locked { what: "material" }.into());
    }
    if updated.quantity != current.quantity {
        datasets.resize(id, &current.project_id, updated.quantity)?;
    }
    sync_stock(&tx, Some(&current), &updated)?;
    tx.commit()?;
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db, workflows::dataset};
    use kemxtri_inventory::{StockDirection, StockMovementInput};
    use kemxtri_projects::{ProjectInput, SecurityCutDto};
    use rusqlite::Connection;

    #[test]
    fn wristband_edits_and_data_files_update_stock_atomically() {
        let mut conn = Connection::open_in_memory().unwrap();
        db::migrate(&mut conn, &db::all_migrations(), &SystemClock).unwrap();
        let inventory = Inventory::new(&conn, &SystemClock);
        let item = inventory.list_items().unwrap().remove(0);
        inventory
            .record_stock_movement(
                &item.id,
                StockMovementInput {
                    direction: StockDirection::In,
                    quantity: 100,
                    note: String::new(),
                },
            )
            .unwrap();
        let project = Projects::new(&conn, &SystemClock)
            .create_project(ProjectInput {
                name: "Test project".into(),
                description: String::new(),
            })
            .unwrap();
        let state = AppState {
            db: conn.into(),
            data_dir: std::env::temp_dir(),
            assets_dir: std::env::temp_dir(),
            generation: Default::default(),
        };
        let mut input = WristbandInput {
            name: "Test wristband".into(),
            description: String::new(),
            category: "Event".into(),
            material: item.name,
            quantity: 30,
            security_cut: SecurityCutDto::Left,
        };
        let wristband = create(&state, &project.id, input.clone()).unwrap();
        let balance = || {
            let conn = state.lock_db().unwrap();
            Inventory::new(&conn, &SystemClock).list_items().unwrap()[0].stock_on_hand
        };
        assert_eq!(balance(), 70);
        input.quantity = 50;
        update(&state, &wristband.id, input.clone()).unwrap();
        assert_eq!(balance(), 50);
        input.quantity = 101;
        assert!(update(&state, &wristband.id, input).is_err());
        assert_eq!(balance(), 50);
        assert_eq!(
            Projects::new(&state.lock_db().unwrap(), &SystemClock)
                .get_wristband(&wristband.id)
                .unwrap()
                .quantity,
            50
        );

        let path = state
            .data_dir
            .join(format!("kemxtri-stock-{}.csv", wristband.id));
        let path_str = path.to_str().unwrap();
        std::fs::write(&path, "Attendee\nAlpha\nBravo\nCharlie\n").unwrap();
        let imported = dataset::import_file(&state, &wristband.id, path_str, true);
        std::fs::remove_file(&path).unwrap();
        imported.unwrap();
        assert_eq!(balance(), 97);

        std::fs::write(&path, "Attendee\nDelta\nEcho\n").unwrap();
        let appended = dataset::append_file(&state, &wristband.id, path_str, true);
        std::fs::remove_file(&path).unwrap();
        appended.unwrap();
        assert_eq!(balance(), 95);
    }
}
