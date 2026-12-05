//! Registration intents are committed before network I/O, independently of
//! the local edit. The edit records a commit marker in its own transaction.

use std::path::Path;

use rusqlite::{Connection, params};
use serde_json::{Value, json};

use super::outbox;
use crate::error::CommandError;

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path.join("registration-journal.sqlite"))?;
    conn.execute_batch(
        "PRAGMA synchronous = FULL;
         CREATE TABLE IF NOT EXISTS attempts (
             operation TEXT NOT NULL,
             key TEXT NOT NULL UNIQUE,
             wristband TEXT NOT NULL,
             project TEXT NOT NULL,
             origin TEXT NOT NULL,
             body TEXT NOT NULL
         ) STRICT;",
    )?;
    Ok(conn)
}

pub(crate) fn record(
    path: &Path,
    operation: &str,
    key: &str,
    origin: &Value,
    command: &str,
    request: &Value,
) -> Result<(), CommandError> {
    let conn = open(path)?;
    conn.execute(
        "INSERT INTO attempts (operation, key, wristband, project, origin, body)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            operation,
            key,
            request["wristbandId"].as_str(),
            request["projectId"].as_str(),
            origin.to_string(),
            json!({"command": command, "key": key, "request": request}).to_string(),
        ],
    )?;
    Ok(())
}

fn marker(operation: &str) -> String {
    format!("studio.registration:{operation}")
}

pub(crate) fn mark_committed(conn: &Connection, operation: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO system_settings (key, value) VALUES (?1, 'committed')",
        [marker(operation)],
    )?;
    Ok(())
}

/// Call with the main connection locked and no edit transaction open. Recover
/// a rolled-back group as one item so older, overlapping receipts can be
/// filtered before any retirement is sent. The group ID makes re-transfer
/// harmless if Studio stops after committing the outbox item.
pub(crate) fn transfer(path: &Path, main: &Connection) -> Result<(), CommandError> {
    if !path
        .join("registration-journal.sqlite")
        .try_exists()
        .map_err(CommandError::file_io)?
    {
        return Ok(());
    }
    let journal = open(path)?;
    let groups = {
        let mut statement = journal.prepare(
            "SELECT operation, wristband, project, origin, json_group_array(json(body) ORDER BY rowid), min(key)
             FROM attempts GROUP BY operation, wristband, project, origin ORDER BY min(rowid)",
        )?;
        statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    if groups.is_empty() {
        return Ok(());
    }
    let tx = main.unchecked_transaction()?;
    for (operation, wristband, project, origin, attempts, recovery_key) in &groups {
        let committed: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM system_settings WHERE key = ?1)",
            [marker(operation)],
            |row| row.get(0),
        )?;
        if !committed {
            let payload = json!({
                "queueProjectId": project,
                "origin": decode(origin)?,
                "attempts": decode(attempts)?,
            });
            outbox::enqueue_with_key(
                &tx,
                recovery_key,
                outbox::REGISTRATION_RECOVERY,
                wristband,
                &payload,
            )?;
        }
    }
    tx.commit()?;
    // Every edit uses this application's single main DB lock. Nothing can
    // add an attempt while this snapshot is being transferred.
    journal.execute("DELETE FROM attempts", [])?;
    main.execute(
        "DELETE FROM system_settings WHERE key GLOB 'studio.registration:*'",
        [],
    )?;
    Ok(())
}

fn decode(value: &str) -> Result<Value, CommandError> {
    serde_json::from_str(value).map_err(|error| CommandError::database(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_kernel::clock::SystemClock;
    use kemxtri_project_file::db::{all_migrations, migrate};

    const GROUP: &str = "11111111-1111-4111-8111-111111111111";
    const REQUEST_KEY: &str = "22222222-2222-4222-8222-222222222222";

    fn record_fixture(root: &Path) {
        record(
            root, GROUP, REQUEST_KEY,
            &json!({"server":"http://127.0.0.1:1","user":"fixture","device":"fixture-device"}),
            "codes_reserve_range",
            &json!({"wristbandId":"band","projectId":"project","codes":["R023"],"captureRetirementProof":true}),
        ).unwrap();
    }

    #[test]
    fn facts_claim_checks_for_registrations_since_the_snapshot() {
        let root = std::env::temp_dir().join(format!(
            "kemxtri-registration-claim-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir(&root).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &all_migrations(), &SystemClock).unwrap();
        outbox::enqueue(
            &db,
            outbox::WRISTBAND_FACTS,
            "band",
            &json!({"id":"band","projectId":"project"}),
        )
        .unwrap();
        let facts = outbox::pending(&db).unwrap().remove(0);
        record_fixture(&root);
        assert!(
            super::super::claim_before_send(&db, &root, &facts)
                .unwrap()
                .is_none()
        );
        let items = outbox::pending(&db).unwrap();
        assert_eq!(items[0].kind, outbox::REGISTRATION_RECOVERY);
        outbox::sent(&db, items[0].id).unwrap();
        let delivery = super::super::claim_before_send(&db, &root, &facts)
            .unwrap()
            .unwrap();
        drop(delivery);
        assert!(outbox::unsettled_wristband_facts(&db, "band").unwrap());
        outbox::cancel(&db, outbox::WRISTBAND_FACTS, "band").unwrap();
        assert!(outbox::unsettled_wristband_facts(&db, "band").unwrap());
        outbox::sent(&db, facts.id).unwrap();
        assert!(!outbox::unsettled_wristband_facts(&db, "band").unwrap());
        drop(db);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn registration_crash_child() {
        let Some(root) = std::env::var_os("KEMXTRI_TEST_REGISTRATION_CRASH") else {
            return;
        };
        let root = Path::new(&root);
        let db = Connection::open(root.join("studio.sqlite")).unwrap();
        let tx = db.unchecked_transaction().unwrap();
        tx.execute(
            "INSERT INTO system_settings VALUES ('fixture-local-edit', 'saved')",
            [],
        )
        .unwrap();
        record_fixture(root);
        if std::env::var_os("KEMXTRI_TEST_REGISTRATION_COMMIT").is_some() {
            mark_committed(&tx, GROUP).unwrap();
            tx.commit().unwrap();
        }
        // Terminate without unwinding or running a registry or SQLite destructor.
        std::process::exit(73);
    }

    #[test]
    fn registration_core_loopback_child() {
        use crate::{server_link, state::AppState};
        const PROJECT: &str = "55000000-0000-4000-8000-000000000001";
        const WRISTBAND: &str = "55000000-0000-4000-8000-000000000002";

        let Some(root) = std::env::var_os("KEMXTRI_TEST_REGISTRATION_RUNTIME") else {
            return;
        };
        let root = Path::new(&root);
        let mut db = Connection::open(root.join("studio.sqlite")).unwrap();
        migrate(&mut db, &all_migrations(), &SystemClock).unwrap();
        let state = AppState {
            db: std::sync::Mutex::new(db),
            data_dir: root.to_path_buf(),
            assets_dir: root.to_path_buf(),
            generation: Default::default(),
            keychain_id: "fixture".into(),
            default_server_url: "http://127.0.0.1:1",
        };
        let link = server_link::fixture_link(
            std::env::var("KEMXTRI_TEST_REGISTRATION_ORIGIN").unwrap(),
            std::env::var("KEMXTRI_TEST_REGISTRATION_TOKEN").unwrap(),
            std::env::var("KEMXTRI_TEST_REGISTRATION_DEVICE").unwrap(),
        );
        if std::env::var_os("KEMXTRI_TEST_REGISTRATION_RECOVER").is_some() {
            super::super::prepare_startup(&state).unwrap();
            super::super::drain(&state, &link, None).unwrap();
            super::super::drain(&state, &link, None).unwrap();
            assert!(
                outbox::pending(&state.lock_db().unwrap())
                    .unwrap()
                    .is_empty()
            );
            return;
        }
        let conn = state.lock_db().unwrap();
        conn.execute(
            "INSERT INTO projects_projects (id,name,description,created_at_ms,updated_at_ms)
             VALUES (?1,'Fixture project','',0,0);",
            [PROJECT],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO projects_wristbands
                 (id,project_id,name,name_key,category,material,quantity,security_cut,status,created_at_ms,updated_at_ms)
             VALUES (?1,?2,'Fixture startup band','fixture startup band','Fixture','fixture-unstocked',1,'left','in_progress',0,0);",
            [WRISTBAND, PROJECT],
        ).unwrap();
        // A real edit can leave facts queued from before the registration.
        server_link::sync_wristband(&conn, WRISTBAND).unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        tx.execute(
            "INSERT INTO dataset_issued_codes (code,wristband_id,project_id,source,status,issued_at_ms)
             VALUES ('FIX-PROCESS',?1,?2,'manual','active',20)",
            [WRISTBAND, PROJECT],
        ).unwrap();
        let result = server_link::fixture_register(
            &state,
            &conn,
            link,
            json!({
                "wristbandId":WRISTBAND, "projectId":PROJECT,
                "source":"manual", "codes":["FIX-PROCESS"], "captureRetirementProof":true,
            }),
        )
        .unwrap_or_else(|_| panic!("fixture registration failed"));
        assert_eq!(
            result["rollbackRetirements"][0]["codes"],
            json!(["FIX-PROCESS"])
        );
        std::process::exit(73);
    }

    #[test]
    fn after_process_exit_registration_tracks_the_local_transaction() {
        for committed in [false, true] {
            let root = std::env::temp_dir().join(format!(
                "kemxtri-studio-registration-{}",
                uuid::Uuid::new_v4()
            ));
            std::fs::create_dir(&root).unwrap();
            let db_path = root.join("studio.sqlite");
            let mut db = Connection::open(&db_path).unwrap();
            migrate(&mut db, &all_migrations(), &SystemClock).unwrap();
            drop(db);
            let mut process = std::process::Command::new(std::env::current_exe().unwrap());
            process
                .args([
                    "--exact",
                    "sync::registrations::tests::registration_crash_child",
                ])
                .env("KEMXTRI_TEST_REGISTRATION_CRASH", &root)
                .env_remove("KEMXTRI_TEST_REGISTRATION_COMMIT");
            if committed {
                process.env("KEMXTRI_TEST_REGISTRATION_COMMIT", "1");
            }
            let output = process.output().unwrap();
            assert_eq!(output.status.code(), Some(73), "{output:?}");

            let db = Connection::open(&db_path).unwrap();
            let local_edit: bool = db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM system_settings WHERE key = 'fixture-local-edit')",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(local_edit, committed);
            transfer(&root, &db).unwrap();
            let queued = outbox::pending(&db).unwrap();
            if committed {
                assert!(queued.is_empty());
            } else {
                assert_eq!(queued.len(), 1);
                assert_eq!(queued[0].kind, outbox::REGISTRATION_RECOVERY);
                assert_eq!(queued[0].scope, "band");
                assert_eq!(queued[0].body["attempts"][0]["key"], REQUEST_KEY);
                assert_eq!(
                    queued[0].body["attempts"][0]["request"]["codes"],
                    json!(["R023"])
                );
                // Simulate a stop after enqueue but before the journal was cleared.
                record_fixture(&root);
                transfer(&root, &db).unwrap();
                assert_eq!(outbox::pending(&db).unwrap().len(), 1);
            }
            drop(db);
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
