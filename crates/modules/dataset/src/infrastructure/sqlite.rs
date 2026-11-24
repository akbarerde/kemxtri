//! [`DatasetRepository`] over a borrowed SQLite connection.

use rusqlite::{Connection, OptionalExtension, params};

use crate::application::ports::{DatasetRepository, QrSetup, QrSource};
use crate::domain::{NumberFormat, QrCharset, QrFormat};

pub(crate) struct SqliteDatasetRepository<'a>(&'a Connection);

impl<'a> SqliteDatasetRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

fn text(e: rusqlite::Error) -> String {
    e.to_string()
}

impl DatasetRepository for SqliteDatasetRepository<'_> {
    fn atomically<T, E: From<String>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        // A savepoint, so it also works inside the caller's transaction.
        self.0
            .execute_batch("SAVEPOINT dataset_op")
            .map_err(|e| E::from(text(e)))?;
        match f() {
            Ok(value) => {
                self.0
                    .execute_batch("RELEASE dataset_op")
                    .map_err(|e| E::from(text(e)))?;
                Ok(value)
            }
            Err(error) => {
                let _ = self
                    .0
                    .execute_batch("ROLLBACK TO dataset_op; RELEASE dataset_op");
                Err(error)
            }
        }
    }

    fn qr_setup(&self, wristband_id: &str) -> Result<Option<QrSetup>, String> {
        let row = self
            .0
            .query_row(
                "SELECT project_id, source, prefix, charset, length
                 FROM dataset_qr_setups WHERE wristband_id = ?1",
                [wristband_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<u32>>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(text)?;
        let Some((project_id, source, prefix, charset, length)) = row else {
            return Ok(None);
        };
        let source =
            QrSource::parse(&source).ok_or_else(|| format!("unknown QR source {source}"))?;
        let format = match (prefix, charset, length) {
            (Some(prefix), Some(charset), Some(length)) => Some(QrFormat {
                prefix,
                charset: QrCharset::parse(&charset)
                    .ok_or_else(|| format!("unknown charset {charset}"))?,
                length,
            }),
            _ => None,
        };
        Ok(Some(QrSetup {
            project_id,
            source,
            format,
        }))
    }

    fn save_qr_setup(
        &self,
        wristband_id: &str,
        setup: &QrSetup,
        now_ms: i64,
    ) -> Result<(), String> {
        let format = setup.format.as_ref();
        self.0
            .execute(
                "INSERT INTO dataset_qr_setups
                    (wristband_id, project_id, source, prefix, charset, length, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (wristband_id) DO UPDATE SET
                    project_id = excluded.project_id, source = excluded.source,
                    prefix = excluded.prefix, charset = excluded.charset,
                    length = excluded.length, updated_at_ms = excluded.updated_at_ms",
                params![
                    wristband_id,
                    setup.project_id,
                    setup.source.as_str(),
                    format.map(|f| f.prefix.as_str()),
                    format.map(|f| f.charset.as_str()),
                    format.map(|f| f.length),
                    now_ms
                ],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn number_format(&self, wristband_id: &str) -> Result<Option<NumberFormat>, String> {
        self.0
            .query_row(
                "SELECT prefix, digits, start FROM dataset_number_formats WHERE wristband_id = ?1",
                [wristband_id],
                |r| {
                    Ok(NumberFormat {
                        prefix: r.get(0)?,
                        digits: r.get(1)?,
                        start: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(text)
    }

    fn save_number_format(
        &self,
        wristband_id: &str,
        format: &NumberFormat,
        now_ms: i64,
    ) -> Result<(), String> {
        self.0
            .execute(
                "INSERT INTO dataset_number_formats (wristband_id, prefix, digits, start, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (wristband_id) DO UPDATE SET
                    prefix = excluded.prefix, digits = excluded.digits,
                    start = excluded.start, updated_at_ms = excluded.updated_at_ms",
                params![wristband_id, format.prefix, format.digits, format.start, now_ms],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn record_count(&self, wristband_id: &str) -> Result<u32, String> {
        self.0
            .query_row(
                "SELECT COUNT(*) FROM dataset_records WHERE wristband_id = ?1",
                [wristband_id],
                |r| r.get(0),
            )
            .map_err(text)
    }

    fn records(
        &self,
        wristband_id: &str,
        first: u32,
        last: u32,
    ) -> Result<Vec<(u32, String)>, String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "SELECT no, qr_code FROM dataset_records
                 WHERE wristband_id = ?1 AND no BETWEEN ?2 AND ?3 ORDER BY no",
            )
            .map_err(text)?;
        let rows = stmt
            .query_map(params![wristband_id, first, last], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(text)?;
        rows.collect::<Result<_, _>>().map_err(text)
    }

    fn insert_records(
        &self,
        wristband_id: &str,
        project_id: &str,
        first_no: u32,
        codes: &[String],
    ) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "INSERT INTO dataset_records (wristband_id, no, project_id, qr_code)
                 VALUES (?1, ?2, ?3, ?4)",
            )
            .map_err(text)?;
        for (i, code) in codes.iter().enumerate() {
            stmt.execute(params![wristband_id, first_no + i as u32, project_id, code])
                .map_err(text)?;
        }
        Ok(())
    }

    fn delete_records_from(&self, wristband_id: &str, from_no: u32) -> Result<Vec<String>, String> {
        let codes: Vec<String> = {
            let mut stmt = self
                .0
                .prepare_cached(
                    "SELECT qr_code FROM dataset_records
                     WHERE wristband_id = ?1 AND no >= ?2 ORDER BY no",
                )
                .map_err(text)?;
            let rows = stmt
                .query_map(params![wristband_id, from_no], |r| r.get(0))
                .map_err(text)?;
            rows.collect::<Result<_, _>>().map_err(text)?
        };
        self.0
            .execute(
                "DELETE FROM dataset_records WHERE wristband_id = ?1 AND no >= ?2",
                params![wristband_id, from_no],
            )
            .map_err(text)?;
        Ok(codes)
    }

    fn ever_issued(&self, code: &str) -> Result<bool, String> {
        let mut stmt = self
            .0
            .prepare_cached("SELECT 1 FROM dataset_issued_codes WHERE code = ?1 LIMIT 1")
            .map_err(text)?;
        stmt.exists([code]).map_err(text)
    }

    fn used_in_project(
        &self,
        project_id: &str,
        except: Option<&str>,
        code: &str,
    ) -> Result<bool, String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "SELECT 1 FROM dataset_records
                 WHERE project_id = ?1 AND qr_code = ?2 AND wristband_id IS NOT ?3 LIMIT 1",
            )
            .map_err(text)?;
        stmt.exists(params![project_id, code, except]).map_err(text)
    }

    fn used_in_other_projects(&self, project_id: &str, code: &str) -> Result<bool, String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "SELECT 1 FROM dataset_issued_codes
                 WHERE code = ?1 AND project_id <> ?2 AND status = 'active' LIMIT 1",
            )
            .map_err(text)?;
        stmt.exists(params![code, project_id]).map_err(text)
    }

    fn issue(
        &self,
        codes: &[String],
        wristband_id: &str,
        project_id: &str,
        source: QrSource,
        now_ms: i64,
    ) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "INSERT INTO dataset_issued_codes
                    (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms)
                 VALUES (?1, ?2, ?3, ?4, 'active', ?5, NULL)
                 ON CONFLICT (code, wristband_id) DO UPDATE SET
                    project_id = excluded.project_id, source = excluded.source,
                    status = 'active', issued_at_ms = excluded.issued_at_ms,
                    retired_at_ms = NULL",
            )
            .map_err(text)?;
        for code in codes {
            stmt.execute(params![
                code,
                wristband_id,
                project_id,
                source.as_str(),
                now_ms
            ])
            .map_err(text)?;
        }
        Ok(())
    }

    fn retire(&self, wristband_id: &str, codes: &[String], now_ms: i64) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?3
                 WHERE code = ?1 AND wristband_id = ?2 AND status = 'active'",
            )
            .map_err(text)?;
        for code in codes {
            stmt.execute(params![code, wristband_id, now_ms])
                .map_err(text)?;
        }
        Ok(())
    }

    fn retire_all(&self, wristband_id: &str, now_ms: i64) -> Result<(), String> {
        self.0
            .execute(
                "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?2
                 WHERE wristband_id = ?1 AND status = 'active'",
                params![wristband_id, now_ms],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn active_count(&self) -> Result<u32, String> {
        self.0
            .query_row(
                "SELECT COUNT(*) FROM dataset_issued_codes WHERE status = 'active'",
                [],
                |r| r.get(0),
            )
            .map_err(text)
    }

    fn locked_at(&self, wristband_id: &str) -> Result<Option<i64>, String> {
        self.0
            .query_row(
                "SELECT locked_at_ms FROM dataset_locks WHERE wristband_id = ?1",
                [wristband_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(text)
    }

    fn set_lock(&self, wristband_id: &str, at_ms: Option<i64>, now_ms: i64) -> Result<(), String> {
        match at_ms {
            Some(at) => self.0.execute(
                "INSERT INTO dataset_locks (wristband_id, locked_at_ms) VALUES (?1, ?2)
                 ON CONFLICT (wristband_id) DO UPDATE SET locked_at_ms = excluded.locked_at_ms",
                params![wristband_id, at],
            ),
            None => self.0.execute(
                "DELETE FROM dataset_locks WHERE wristband_id = ?1",
                [wristband_id],
            ),
        }
        .map_err(text)?;
        self.0
            .execute(
                "INSERT INTO dataset_lock_events (wristband_id, action, at_ms) VALUES (?1, ?2, ?3)",
                params![
                    wristband_id,
                    if at_ms.is_some() { "lock" } else { "unlock" },
                    now_ms
                ],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn forget(&self, wristband_id: &str) -> Result<(), String> {
        for table in [
            "dataset_qr_setups",
            "dataset_number_formats",
            "dataset_records",
            "dataset_locks",
        ] {
            self.0
                .execute(
                    &format!("DELETE FROM {table} WHERE wristband_id = ?1"),
                    [wristband_id],
                )
                .map_err(text)?;
        }
        Ok(())
    }
}
