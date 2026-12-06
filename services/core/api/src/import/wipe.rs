//! Replaces the selected modules of a previous import, inside the import transaction.

use kemxtri_postgres::Tx;

use super::ImportError;
use crate::services;

pub(super) fn check_host(url: &str, live_server: bool) -> Result<(), ImportError> {
    let db: postgres::Config = url.parse()?;
    let local = !db.get_hosts().is_empty()
        && db.get_hosts().iter().all(|host| match host {
            postgres::config::Host::Tcp(name) => {
                name.eq_ignore_ascii_case("localhost")
                    || name
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            }
            #[cfg(unix)]
            postgres::config::Host::Unix(_) => true,
        })
        && db.get_hostaddrs().iter().all(std::net::IpAddr::is_loopback);
    if !live_server && !local {
        return Err(ImportError::Refused(
            "--wipe refused for a remote database without --i-understand-this-is-the-live-server."
                .into(),
        ));
    }
    Ok(())
}

pub(super) fn reset(tx: &Tx<'_>, names: &[&str]) -> Result<(), ImportError> {
    let studio = names.contains(&"studio");
    let codes = names.contains(&"codes");
    let mut replaced_schema = false;
    // Also serialize with schema migrations. The migrations ledger is already
    // current, so rebuilding a schema replays its existing steps verbatim.
    tx.batch("SELECT pg_advisory_xact_lock(4207)")?;
    for module in services::migrations() {
        if !names.contains(&module.module) && !(module.schema == "studio" && codes) {
            continue;
        }
        let rows = tx.query(
            "SELECT format('%I.%I', table_schema, table_name), table_name,
                    bool_or(column_name = 'changed_by')
               FROM information_schema.columns WHERE table_schema = $1
               GROUP BY table_schema, table_name ORDER BY table_name",
            &[&module.schema],
        )?;
        let mut tables = Vec::new();
        for row in rows {
            let table: String = row.try_get(0)?;
            let name: &str = row.try_get(1)?;
            if module.schema == "studio"
                && ((name == "issued_codes" && !codes) || (name != "issued_codes" && !studio))
            {
                continue;
            }
            tx.batch(&format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"))?;
            let condition = if row.try_get::<_, bool>(2)? {
                "changed_by NOT IN ('import', 'system')"
            } else if table == "studio.bundles" {
                "created_by <> 'import'"
            } else if table == "studio.locks" {
                "TRUE"
            } else {
                "FALSE"
            };
            if tx
                .query_one(
                    &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {condition})"),
                    &[],
                )?
                .try_get::<_, bool>(0)?
            {
                return Err(ImportError::Refused(format!(
                    "--wipe refused: {table} contains work outside the import."
                )));
            }
            tables.push(table);
        }
        if module.schema == "studio" && studio != codes {
            // The directory and registry are independently selectable and share
            // this schema. Neither contains migration seed rows.
            tx.batch(&format!("TRUNCATE {}", tables.join(", ")))?;
        } else {
            let schema = module.schema;
            tx.batch(&format!(
                "DROP SCHEMA \"{schema}\" CASCADE; CREATE SCHEMA \"{schema}\""
            ))?;
            for (_, sql) in module.steps {
                tx.batch(sql)?;
            }
            replaced_schema = true;
        }
        tx.execute(
            "WITH generations AS (
                 INSERT INTO audit.target_generations (target_type, generation)
                 SELECT table_ref, 1 FROM unnest($2::text[]) AS reset_tables(table_ref)
                 ON CONFLICT (target_type) DO UPDATE
                     SET generation = audit.target_generations.generation + 1
                 RETURNING target_type, generation
             )
             INSERT INTO audit.audit_logs (actor_id, action, target_type, target_ref, reason, outcome)
             SELECT $1, 'reset', 'legacy_import',
                    jsonb_build_object('tables', $2::text[], 'generations', jsonb_object_agg(target_type, generation)),
                    'legacy_import_wipe', 'succeeded'
             FROM generations",
            &[&super::IMPORT_USER, &tables],
        )?;
    }
    if replaced_schema {
        tx.batch(services::HUB_PROJECTIONS)?;
        tx.batch(services::UID_CAPACITY_GUARD)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use kemxtri_postgres::{Audit, Pool, SYSTEM_MIGRATIONS, Tx, error::CommandError, migrate, run};
    use rusqlite::Connection;

    use super::{ImportError, reset, services};
    use crate::import::inventory::import_inventory;

    const PROJECT: &str =
        "INSERT INTO studio.projects (id, name, updated_at_ms, changed_by, changed_at_ms)
                          VALUES ('fixture-project', 'Fixture Project', 0, 'import', 0);";
    const CODE: &str = "INSERT INTO studio.issued_codes
                       (code, wristband_id, project_id, source, status, issued_at_ms, changed_by)
                       VALUES ('fixture-code', 'fixture-band', 'fixture-project', 'imported', 'active', 0, 'import');";

    fn import_movement(tx: &Tx<'_>, item: &str, quantity: i64) -> Result<(), CommandError> {
        let source = Connection::open_in_memory().map_err(ImportError::from)?;
        source
            .execute_batch(
                "CREATE TABLE inventory_categories (category_key, name, description, uom, parent_key);
                 CREATE TABLE inventory_items (id, name, name_key, category, category_key,
                     created_at_ms, updated_at_ms, uom, specifications, code, code_key, min_stock_milli);
                 CREATE TABLE inventory_stock_movements (id, item_id, item_code, item_name,
                     item_category, kind, qty_milli, balance_after_milli, unit_cost_sen, value_sen,
                     value_after_sen, reference, ref_kind, ref_id, note, recorded_at_ms);
                 CREATE TABLE inventory_opnames (id, number, status, note, created_at_ms, posted_at_ms);
                 CREATE TABLE inventory_opname_lines (opname_id, item_id, counted_milli, system_milli,
                     item_code, item_name, item_category, uom);",
            )
            .map_err(ImportError::from)?;
        source
            .execute(
                "INSERT INTO inventory_items
                 VALUES (?1, ?1, ?1, 'Material', 'material', 0, 0, 'pcs', '', ?1, ?1, 0)",
                [item],
            )
            .map_err(ImportError::from)?;
        source
            .execute(
                "INSERT INTO inventory_stock_movements
                 VALUES (41, ?1, ?1, ?1, 'Material', 'in', ?2, ?2, 100, 100, 100,
                         ?1, NULL, NULL, '', 0)",
                rusqlite::params![item, quantity],
            )
            .map_err(ImportError::from)?;
        let audit = Audit::new(super::super::IMPORT_USER, 0);
        audit.set_context(tx, "legacy_import")?;
        import_inventory(&source, tx, &audit)?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires a disposable PostgreSQL 17 database"]
    async fn f01_03_import_wipe_preserves_projections_and_audit() {
        let pool = tokio::task::spawn_blocking(|| {
            let pool =
                Pool::connect(&std::env::var("KEMXTRI_F01_03_DATABASE_URL").unwrap()).unwrap();
            let mut modules = vec![SYSTEM_MIGRATIONS, crate::auth::MIGRATIONS];
            modules.extend(services::migrations());
            migrate(&pool, &modules).unwrap();
            pool
        })
        .await
        .unwrap();

        run(&pool, |tx| {
            tx.batch(PROJECT)?;
            tx.batch(CODE)?;
            reset(tx, &["codes"])?;
            let row = tx.query_one(
                "SELECT EXISTS(SELECT FROM wristbands.legacy_studio_projects),
                        NOT EXISTS(SELECT FROM wristbands.legacy_issued_codes)",
                &[],
            )?;
            assert!(row.get::<_, bool>(0) && row.get::<_, bool>(1));
            tx.batch(CODE)?;
            Ok(())
        })
        .await
        .unwrap();

        let failed = run(&pool, |tx| {
            reset(tx, &["studio", "codes"])?;
            tx.batch("SELECT 1 / 0")?;
            Ok(())
        })
        .await;
        assert!(failed.is_err());

        run(&pool, |tx| {
            assert!(tx.query_one("SELECT EXISTS(SELECT FROM wristbands.legacy_issued_codes)", &[])?
                .get::<_, bool>(0));
            reset(tx, &["studio", "codes"])?;
            // The Studio schema was recreated; reserved UIDs must stay out of the new registry.
            assert!(tx
                .query_one(
                    "SELECT EXISTS(SELECT FROM pg_trigger WHERE NOT tgisinternal
                        AND tgname = 'reject_reserved_uid'
                        AND tgrelid = 'studio.issued_codes'::regclass)",
                    &[],
                )?
                .get::<_, bool>(0));
            tx.batch(PROJECT)?;
            tx.batch(CODE)?;
            let row = tx.query_one(
                "SELECT (SELECT count(*) FROM wristbands.legacy_studio_projects),
                        (SELECT count(*) FROM wristbands.legacy_issued_codes),
                        (SELECT count(*) FROM system.legacy_tenant_reviews
                           WHERE source = 'studio.issued_codes' AND reason = 'missing_wristband'),
                        (SELECT count(DISTINCT target_ref ->> 'audit_ref')
                           FROM audit.audit_logs WHERE target_type = 'studio.issued_codes'
                           AND target_ref ->> 'project_id' = 'fixture-project' AND NOT (target_ref ? 'code')),
                        (SELECT count(*) FROM audit.audit_logs WHERE action = 'reset' AND reason = 'legacy_import_wipe'),
                        (SELECT generation FROM audit.target_generations WHERE target_type = 'studio.issued_codes'),
                        (SELECT count(*) FROM public.schema_migrations WHERE module = 'hub_data')",
                &[],
            )?;
            for (index, count) in [1_i64, 1, 1, 3, 2, 2, 1].into_iter().enumerate() {
                assert_eq!(row.get::<_, i64>(index), count, "wipe check {index}");
            }
            Ok(())
        })
        .await
        .unwrap();
        run(&pool, |tx| import_movement(tx, "first-source", 1000))
            .await
            .unwrap();

        run(&pool, |tx| {
            tx.batch(
                "UPDATE inventory.stock_movements SET note = 'SQL maintenance' WHERE id = 41",
            )?;
            let row = tx.query_one(
                "SELECT m.changed_by = 'import' AND a.actor_id = 'db:' || session_user
                   AND a.reason = 'database_write'
                 FROM inventory.stock_movements m JOIN audit.audit_logs a
                   ON a.target_ref ->> 'id' = m.id::text
                 WHERE a.target_type = 'inventory.stock_movements' AND a.action = 'update'",
                &[],
            )?;
            assert!(row.get::<_, bool>(0));
            Ok(())
        })
        .await
        .unwrap();

        run(&pool, |tx| {
            reset(tx, &["inventory"])?;
            import_movement(tx, "second-source", 5000)?;
            let row = tx.query_one(
                "SELECT m.reference, m.qty_milli,
                        (SELECT array_agg((target_ref ->> 'audit_generation')::bigint ORDER BY id)
                         FROM audit.audit_logs WHERE target_type = 'inventory.stock_movements'
                           AND target_ref ->> 'id' = '41' AND action = 'insert'
                           AND actor_id = 'import' AND reason = 'legacy_import'),
                        (SELECT target_ref -> 'generations' ->> 'inventory.stock_movements'
                         FROM audit.audit_logs WHERE action = 'reset'
                           AND target_ref -> 'generations' ? 'inventory.stock_movements')
                 FROM inventory.stock_movements m WHERE id = 41",
                &[],
            )?;
            assert_eq!(row.get::<_, &str>(0), "second-source");
            assert_eq!(row.get::<_, i64>(1), 5000);
            assert_eq!(row.get::<_, Vec<i64>>(2), [0, 1]);
            assert_eq!(row.get::<_, &str>(3), "1");
            Ok(())
        })
        .await
        .unwrap();

        run(&pool, |tx| {
            let before = crate::rpc::retirement_scope(tx, "fixture-band")?;
            let code: String = tx.query_one(
                "SELECT audit_ref::text || ':' || xmin::text FROM studio.issued_codes WHERE code = 'fixture-code'",
                &[],
            )?.get(0);
            tx.batch(
                "INSERT INTO studio.wristbands
                   (id, project_id, name, quantity, status, updated_at_ms, changed_by, changed_at_ms)
                 VALUES ('fixture-band', 'fixture-project', 'Fixture Band', 1, 'in_progress', 0, 'import', 0)",
            )?;
            reset(tx, &["studio"])?;
            assert_ne!(crate::rpc::retirement_scope(tx, "fixture-band")?, before);
            let row = tx.query_one(
                "SELECT NOT EXISTS(SELECT FROM studio.wristbands WHERE id = 'fixture-band'),
                        audit_ref::text || ':' || xmin::text FROM studio.issued_codes WHERE code = 'fixture-code'",
                &[],
            )?;
            assert!(row.get::<_, bool>(0));
            assert_eq!(row.get::<_, &str>(1), code);
            Ok(())
        }).await.unwrap();

        tokio::task::spawn_blocking(move || drop(pool))
            .await
            .unwrap();
    }
}
