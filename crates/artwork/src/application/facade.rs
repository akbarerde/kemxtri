//! The public use cases of the artwork module.

use std::collections::BTreeSet;
use std::path::Path;

use kemxtri_kernel::clock::{Clock, js_timestamp_ms};
use kemxtri_kernel::message::Message;
use rusqlite::Connection;

use super::dto::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, ArtworkKindDto};
use super::error::ArtworksError;
use super::ports::{ArtworkInspector, ArtworkRecord, ArtworkRepository, AssetStore};
use crate::domain::{ArtworkFacts, ArtworkKind, ArtworkRules, FileName, Placement};
use crate::infrastructure::fs_store::FsAssetStore;
use crate::infrastructure::inspector::EngineInspector;
use crate::infrastructure::sqlite::SqliteArtworkRepository;

/// Artwork use cases over one SQLite connection and an asset folder.
pub struct Artworks<'a> {
    repo: SqliteArtworkRepository<'a>,
    store: FsAssetStore,
    clock: &'a dyn Clock,
}

impl<'a> Artworks<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]) storing
    /// files under `assets_dir`.
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock, assets_dir: &Path) -> Self {
        Self {
            repo: SqliteArtworkRepository::new(conn),
            store: FsAssetStore::new(assets_dir),
            clock,
        }
    }

    /// Rejects files over the size limit before anyone reads them (callers
    /// check the file's metadata length first).
    pub fn check_size(byte_size: u64) -> Result<(), ArtworksError> {
        Ok(ArtworkRules::check_size(byte_size)?)
    }

    /// Checks a file without storing it: its kind, size and whether it is
    /// already 225 × 20 mm.
    pub fn inspect(&self, file_name: &str, bytes: &[u8]) -> Result<ArtworkFileDto, ArtworksError> {
        let file_name = FileName::parse(file_name)?;
        let (facts, exact) = Self::facts(bytes)?;
        let (width_mm, height_mm, width_px, height_px) = sizes(&facts);
        Ok(ArtworkFileDto {
            file_name: file_name.as_str().to_owned(),
            kind: kind_dto(facts.kind()),
            exact,
            width_mm,
            height_mm,
            width_px,
            height_px,
        })
    }

    /// Validates `bytes` as artwork for `wristband_id`, stores the file and
    /// records it, replacing any earlier artwork of that wristband. Artwork
    /// that is not 225 × 20 mm needs `fit` (Fill or Fit). Nothing is stored
    /// when validation fails.
    pub fn import(
        &self,
        wristband_id: &str,
        file_name: &str,
        bytes: &[u8],
        fit: Option<ArtworkFitDto>,
    ) -> Result<ArtworkDto, ArtworksError> {
        let file_name = FileName::parse(file_name)?;
        let (facts, exact) = Self::facts(bytes)?;
        let fit = ArtworkRules::fit(exact, fit.map(fit_domain))?;
        let kind = facts.kind();
        let sha256 = self
            .store
            .put(bytes, kind.extension())
            .map_err(ArtworksError::Storage)?;
        let (width_mm, height_mm, width_px, height_px) = sizes(&facts);
        let record = ArtworkRecord {
            wristband_id: wristband_id.to_owned(),
            sha256,
            file_name: file_name.as_str().to_owned(),
            // check_size guarantees it fits.
            byte_size: u32::try_from(bytes.len()).unwrap_or(u32::MAX),
            kind,
            fit,
            trim_width_mm: width_mm.unwrap_or(0.0),
            trim_height_mm: height_mm.unwrap_or(0.0),
            width_px,
            height_px,
            imported_at_ms: self.clock.now_unix_ms(),
        };
        self.repo.upsert(&record).map_err(ArtworksError::Storage)?;
        Ok(to_dto(record))
    }

    /// Changes how a non-exact artwork is placed (Fill or Fit).
    pub fn set_fit(
        &self,
        wristband_id: &str,
        fit: ArtworkFitDto,
    ) -> Result<ArtworkDto, ArtworksError> {
        let mut record = self
            .repo
            .get(wristband_id)
            .map_err(ArtworksError::Storage)?
            .ok_or_else(|| ArtworksError::invalid("error.artwork.missing"))?;
        if record.fit == Placement::Exact {
            return Err(ArtworksError::Invalid {
                field: "fit",
                message: Message::new("error.artwork.exact"),
            });
        }
        record.fit = ArtworkRules::fit(false, Some(fit_domain(fit)))?;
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

    /// The wristband's artwork file with its kind and fit, if any.
    pub fn bytes(
        &self,
        wristband_id: &str,
    ) -> Result<Option<(ArtworkKindDto, ArtworkFitDto, Vec<u8>)>, ArtworksError> {
        match self
            .repo
            .get(wristband_id)
            .map_err(ArtworksError::Storage)?
        {
            Some(record) => self
                .store
                .read(&record.sha256, record.kind.extension())
                .map(|bytes| Some((kind_dto(record.kind), fit_dto(record.fit), bytes)))
                .map_err(ArtworksError::Storage),
            None => Ok(None),
        }
    }

    /// Forgets the wristband's artwork. Succeeds when there is none. The
    /// file stays in the asset folder (it may be shared by content) until
    /// [`Self::remove_unused_files`] runs.
    pub fn remove(&self, wristband_id: &str) -> Result<(), ArtworksError> {
        self.repo
            .delete(wristband_id)
            .map_err(ArtworksError::Storage)
    }

    /// Deletes the stored files no artwork refers to (left by replaced or
    /// removed artwork and deleted wristbands), and partial files of
    /// imports that stopped midway. Returns how many were deleted. Run it
    /// only while nothing else imports artwork.
    pub fn remove_unused_files(&self) -> Result<u32, ArtworksError> {
        let keep: BTreeSet<String> = self
            .repo
            .files()
            .map_err(ArtworksError::Storage)?
            .into_iter()
            .map(|(sha256, kind)| format!("{sha256}.{}", kind.extension()))
            .collect();
        self.store
            .remove_except(&keep)
            .map_err(ArtworksError::Storage)
    }

    /// Inspects and checks `bytes`: the facts and whether they are exact.
    /// Validates artwork bytes and resolves the placement used by Studio.
    pub fn resolve_fit(
        bytes: &[u8],
        chosen: Option<ArtworkFitDto>,
    ) -> Result<ArtworkFitDto, ArtworksError> {
        let (_, exact) = Self::facts(bytes)?;
        Ok(fit_dto(ArtworkRules::fit(exact, chosen.map(fit_domain))?))
    }

    fn facts(bytes: &[u8]) -> Result<(ArtworkFacts, bool), ArtworksError> {
        ArtworkRules::check_size(bytes.len() as u64)?;
        let facts = EngineInspector
            .inspect(bytes)
            .map_err(ArtworksError::inspect)?;
        let exact = ArtworkRules::check(&facts, bytes.len() as u64)?;
        Ok((facts, exact))
    }
}

type Sizes = (Option<f64>, Option<f64>, Option<u32>, Option<u32>);

fn sizes(facts: &ArtworkFacts) -> Sizes {
    match *facts {
        ArtworkFacts::Pdf {
            trim_width_mm,
            trim_height_mm,
            ..
        } => (Some(trim_width_mm), Some(trim_height_mm), None, None),
        ArtworkFacts::Image {
            width_px,
            height_px,
            ..
        } => (None, None, Some(width_px), Some(height_px)),
    }
}

fn kind_dto(kind: ArtworkKind) -> ArtworkKindDto {
    match kind {
        ArtworkKind::Pdf => ArtworkKindDto::Pdf,
        ArtworkKind::Png => ArtworkKindDto::Png,
        ArtworkKind::Jpeg => ArtworkKindDto::Jpeg,
    }
}

fn fit_dto(fit: Placement) -> ArtworkFitDto {
    match fit {
        Placement::Exact => ArtworkFitDto::Exact,
        Placement::Fill => ArtworkFitDto::Fill,
        Placement::Fit => ArtworkFitDto::Fit,
    }
}

fn fit_domain(fit: ArtworkFitDto) -> Placement {
    match fit {
        ArtworkFitDto::Exact => Placement::Exact,
        ArtworkFitDto::Fill => Placement::Fill,
        ArtworkFitDto::Fit => Placement::Fit,
    }
}

fn to_dto(record: ArtworkRecord) -> ArtworkDto {
    let pdf = record.kind == ArtworkKind::Pdf;
    ArtworkDto {
        wristband_id: record.wristband_id,
        file_name: record.file_name,
        byte_size: record.byte_size,
        sha256: record.sha256,
        kind: kind_dto(record.kind),
        fit: fit_dto(record.fit),
        width_mm: pdf.then_some(record.trim_width_mm),
        height_mm: pdf.then_some(record.trim_height_mm),
        width_px: record.width_px,
        height_px: record.height_px,
        imported_at_ms: js_timestamp_ms(record.imported_at_ms),
    }
}
