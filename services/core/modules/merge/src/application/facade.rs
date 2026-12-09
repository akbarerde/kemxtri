//! The public use cases of the merge module.

use kemxtri_kernel::clock::{Clock, js_timestamp_ms};
use kemxtri_kernel::uuid::Uuid;
use rusqlite::Connection;

use super::dto::{CutDto, ElementDto, LayoutDto};
use super::error::LayoutsError;
use super::ports::{LayoutRecord, LayoutRepository, TextMetrics};
use crate::domain::{
    Element, Font, TEXT_SIZE_PT, combine_legacy_qr, number_center_x, qr_panel, text_panel, validate,
};
use crate::infrastructure::metrics::EngineMetrics;
use crate::infrastructure::sqlite::SqliteLayoutRepository;

/// Layout use cases over one SQLite connection.
pub struct Layouts<'a> {
    repo: SqliteLayoutRepository<'a>,
    metrics: EngineMetrics,
    clock: &'a dyn Clock,
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn upgrade_qr(elements: Vec<ElementDto>) -> Vec<ElementDto> {
    let domain = elements.iter().map(Element::from).collect();
    combine_legacy_qr(domain)
        .into_iter()
        .map(ElementDto::from)
        .collect()
}

impl<'a> Layouts<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]).
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteLayoutRepository::new(conn),
            metrics: EngineMetrics,
            clock,
        }
    }

    /// The wristband's layout; no elements and no save time when it has
    /// never been saved.
    pub fn get(&self, wristband_id: &str) -> Result<LayoutDto, LayoutsError> {
        let record = self.repo.get(wristband_id).map_err(LayoutsError::Storage)?;
        Ok(match record {
            Some(r) => {
                let elements = upgrade_qr(r.elements);
                // Stored rows arrived via import/restore verbatim: re-run the
                // same limits save() enforces before any consumer uses them.
                Self::validate(&elements)?;
                LayoutDto {
                    wristband_id: wristband_id.to_owned(),
                    elements,
                    saved_at_ms: Some(js_timestamp_ms(r.saved_at_ms)),
                }
            }
            None => LayoutDto {
                wristband_id: wristband_id.to_owned(),
                elements: Vec::new(),
                saved_at_ms: None,
            },
        })
    }

    /// Checks a layout's elements against the same limits as a saved layout.
    pub fn validate(elements: &[ElementDto]) -> Result<(), LayoutsError> {
        let domain: Vec<Element> = elements.iter().map(Element::from).collect();
        validate(&domain)?;
        Ok(())
    }

    /// Checks and stores the layout, replacing the earlier one. Nothing is
    /// stored when a rule is broken.
    pub fn save(
        &self,
        wristband_id: &str,
        elements: Vec<ElementDto>,
    ) -> Result<LayoutDto, LayoutsError> {
        Self::validate(&elements)?;
        let record = LayoutRecord {
            elements: upgrade_qr(elements),
            saved_at_ms: self.clock.now_unix_ms(),
        };
        self.repo
            .put(wristband_id, &record)
            .map_err(LayoutsError::Storage)?;
        self.get(wristband_id)
    }

    /// Deletes the wristband's layout (no-op when it has none).
    pub fn remove(&self, wristband_id: &str) -> Result<(), LayoutsError> {
        self.repo
            .remove(wristband_id)
            .map_err(LayoutsError::Storage)
    }

    /// The standard QR panel, with the symbol and its UID in one element.
    pub fn qr_panel_preset(&self, cut: CutDto, column: &str) -> Vec<ElementDto> {
        let cap5 = self.metrics.cap_height_mm(Font::GeistMonoBold, 5.0);
        vec![qr_panel(cut.into(), column, cap5, new_id()).into()]
    }

    /// The standard number panel for `cut`, at the far end when the layout
    /// has a QR, bound to `column`.
    pub fn number_panel_preset(
        &self,
        cut: CutDto,
        with_qr: bool,
        column: &str,
        value: &str,
    ) -> ElementDto {
        self.text_preset(column, value, number_center_x(cut.into(), with_qr), 90.0)
    }

    /// Static text at the centre of the wristband.
    pub fn static_text_preset(&self, column: &str, value: &str) -> ElementDto {
        self.text_preset(column, value, 112.5, 0.0)
    }

    fn text_preset(&self, column: &str, value: &str, center_x: f64, rotation: f64) -> ElementDto {
        let ink = self
            .metrics
            .ink_size_mm(value, Font::GeistMonoBold, TEXT_SIZE_PT)
            .unwrap_or_default();
        text_panel(column, new_id(), ink, center_x, rotation).into()
    }
}
