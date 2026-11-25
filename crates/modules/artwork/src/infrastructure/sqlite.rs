//! [`ArtworkRepository`] over a borrowed SQLite connection.

use rusqlite::{Connection, OptionalExtension, params};

use crate::application::ports::{ArtworkRecord, ArtworkRepository};
use crate::domain::{ArtworkKind, Placement};

pub(crate) struct SqliteArtworkRepository<'a>(&'a Connection);

impl<'a> SqliteArtworkRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

impl ArtworkRepository for SqliteArtworkRepository<'_> {
    fn upsert(&self, r: &ArtworkRecord) -> Result<(), String> {
        self.0
            .execute(
                "INSERT INTO artwork_artworks (wristband_id, sha256, file_name, byte_size,
                    trim_width_mm, trim_height_mm, imported_at_ms, kind, fit, width_px, height_px)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT (wristband_id) DO UPDATE SET
                    sha256 = excluded.sha256, file_name = excluded.file_name,
                    byte_size = excluded.byte_size, trim_width_mm = excluded.trim_width_mm,
                    trim_height_mm = excluded.trim_height_mm,
                    imported_at_ms = excluded.imported_at_ms, kind = excluded.kind,
                    fit = excluded.fit, width_px = excluded.width_px,
                    height_px = excluded.height_px",
                params![
                    r.wristband_id,
                    r.sha256,
                    r.file_name,
                    r.byte_size,
                    r.trim_width_mm,
                    r.trim_height_mm,
                    r.imported_at_ms,
                    r.kind.as_str(),
                    r.fit.as_str(),
                    r.width_px,
                    r.height_px
                ],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn get(&self, wristband_id: &str) -> Result<Option<ArtworkRecord>, String> {
        self.0
            .query_row(
                "SELECT wristband_id, sha256, file_name, byte_size, trim_width_mm,
                    trim_height_mm, imported_at_ms, kind, fit, width_px, height_px
                 FROM artwork_artworks WHERE wristband_id = ?1",
                [wristband_id],
                |r| {
                    Ok((
                        ArtworkRecord {
                            wristband_id: r.get(0)?,
                            sha256: r.get(1)?,
                            file_name: r.get(2)?,
                            byte_size: r.get(3)?,
                            kind: ArtworkKind::Pdf,
                            fit: Placement::Exact,
                            trim_width_mm: r.get(4)?,
                            trim_height_mm: r.get(5)?,
                            width_px: r.get(9)?,
                            height_px: r.get(10)?,
                            imported_at_ms: r.get(6)?,
                        },
                        r.get::<_, String>(7)?,
                        r.get::<_, String>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?
            .map(|(mut record, kind, fit)| {
                record.kind = ArtworkKind::parse(&kind)
                    .ok_or_else(|| format!("unknown artwork kind {kind}"))?;
                record.fit =
                    Placement::parse(&fit).ok_or_else(|| format!("unknown artwork fit {fit}"))?;
                Ok(record)
            })
            .transpose()
    }

    fn delete(&self, wristband_id: &str) -> Result<(), String> {
        self.0
            .execute(
                "DELETE FROM artwork_artworks WHERE wristband_id = ?1",
                [wristband_id],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn files(&self) -> Result<Vec<(String, ArtworkKind)>, String> {
        let mut stmt = self
            .0
            .prepare("SELECT DISTINCT sha256, kind FROM artwork_artworks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| e.to_string())?;
        rows.map(|row| {
            let (sha256, kind) = row.map_err(|e| e.to_string())?;
            let kind =
                ArtworkKind::parse(&kind).ok_or_else(|| format!("unknown artwork kind {kind}"))?;
            Ok((sha256, kind))
        })
        .collect()
    }
}
