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
        }
    }
    Ok(())
}
