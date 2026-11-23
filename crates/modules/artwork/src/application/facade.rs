//! The public use cases of the artwork module.

use std::path::Path;

use kemxtri_kernel::clock::Clock;
use rusqlite::Connection;

use super::dto::ArtworkDto;
use super::error::ArtworksError;
use super::ports::{ArtworkRecord, ArtworkRepository, AssetStore, InspectFailure, PdfInspector};
use crate::domain::{ArtworkRules, FileName};
use crate::infrastructure::fs_store::FsAssetStore;
use crate::infrastructure::inspector::EngineInspector;
use crate::infrastructure::sqlite::SqliteArtworkRepository;

/// Artwork use cases over one SQLite connection and an asset folder.
pub struct Artworks<'a> {
    repo: SqliteArtworkRepository<'a>,
    store: FsAssetStore,
    inspector: EngineInspector,
    clock: &'a dyn Clock,
}

impl<'a> Artworks<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]) storing
    /// files under `assets_dir`.
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock, assets_dir: &Path) -> Self {
        Self {
            repo: SqliteArtworkRepository::new(conn),
            store: FsAssetStore::new(assets_dir),
            inspector: EngineInspector,
            clock,
        }
    }

    /// Rejects files over the size limit before anyone reads them (callers
    /// check the file's metadata length first).
    pub fn check_size(byte_size: u64) -> Result<(), ArtworksError> {
        Ok(ArtworkRules::check_size(byte_size)?)
    }

    /// Validates `bytes` as artwork for `wristband_id`, stores the file and
    /// records it, replacing any earlier artwork of that wristband. Nothing
    /// is stored when validation fails.
    pub fn import(
        &self,
        wristband_id: &str,
        file_name: &str,
        bytes: &[u8],
    ) -> Result<ArtworkDto, ArtworksError> {
        let byte_size = bytes.len() as u64;
        ArtworkRules::check_size(byte_size)?;
        let file_name = FileName::parse(file_name)?;
        let facts = self
            .inspector
            .inspect(bytes)
            .map_err(|failure| match failure {
                InspectFailure::Unreadable => ArtworksError::unreadable(),
                InspectFailure::Encrypted => ArtworksError::encrypted(),
            })?;
        ArtworkRules::check(&facts, byte_size)?;

        let sha256 = self.store.put(bytes).map_err(ArtworksError::Storage)?;
        let record = ArtworkRecord {
            wristband_id: wristband_id.to_owned(),
            sha256,
            file_name: file_name.as_str().to_owned(),
            // check_size guarantees it fits.
            byte_size: u32::try_from(byte_size).unwrap_or(u32::MAX),
            trim_width_mm: facts.trim_width_mm,
            trim_height_mm: facts.trim_height_mm,
            imported_at_ms: self.clock.now_unix_ms(),
        };
        self.repo.upsert(&record).map_err(ArtworksError::Storage)?;
        Ok(to_dto(record))
    }

    /// The wristband's artwork, if any.
    pub fn get(&self, wristband_id: &str) -> Result<Option<ArtworkDto>, ArtworksError> {
        Ok(self
            .repo
            .get(wristband_id)
            .map_err(ArtworksError::Storage)?
            .map(to_dto))
    }

    /// The wristband's artwork PDF, if any.
    pub fn pdf_bytes(&self, wristband_id: &str) -> Result<Option<Vec<u8>>, ArtworksError> {
        match self
            .repo
            .get(wristband_id)
            .map_err(ArtworksError::Storage)?
        {
            Some(record) => self
                .store
                .read(&record.sha256)
                .map(Some)
                .map_err(ArtworksError::Storage),
            None => Ok(None),
        }
    }

    /// Forgets the wristband's artwork. Succeeds when there is none. The
    /// file stays in the asset folder (it may be shared by content).
    pub fn remove(&self, wristband_id: &str) -> Result<(), ArtworksError> {
        self.repo
            .delete(wristband_id)
            .map_err(ArtworksError::Storage)
    }
}

fn to_dto(record: ArtworkRecord) -> ArtworkDto {
    ArtworkDto {
        wristband_id: record.wristband_id,
        file_name: record.file_name,
        byte_size: record.byte_size,
        sha256: record.sha256,
        trim_width_mm: record.trim_width_mm,
        trim_height_mm: record.trim_height_mm,
        imported_at_ms: record.imported_at_ms as f64,
    }
}
