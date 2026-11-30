//! Stock Opname: count what is on the shelves, then post the differences
//! as Opname movements.

use super::dto::{OpnameDto, OpnameInput, OpnameLineDto, OpnameStatus, OpnameSummaryDto};
use super::error::InventoryError;
use kemxtri_postgres::expected_version;

use super::facade::{Inventory, Pricing, Source, item_id, optional_text};
use crate::domain::{MovementKind, OpnameId, Qty, STOCK_NOTE_MAX, local_year, uom_allows_decimals};
use crate::infrastructure::opnames::{self, OpnameRow};
use crate::infrastructure::postgres::Saved;

pub struct OpnamePosted {
    pub number: String,
    pub net_value_sen: i64,
}

impl Inventory<'_, '_> {
    /// Every opname, newest first.
    pub fn list_opnames(&self) -> Result<Vec<OpnameSummaryDto>, InventoryError> {
        Ok(opnames::all(self.repo.tx())?
            .into_iter()
            .map(|(row, counted_items, value_sen)| OpnameSummaryDto {
                id: row.id.to_string(),
                number: row.number,
                status: status(row.posted),
                note: row.note,
                created_at_ms: row.created_at_ms as f64,
                posted_at_ms: row.posted_at_ms.map(|ms| ms as f64),
                counted_items,
                difference_value: value_sen as f64 / 100.0,
                version: row.version as f64,
            })
            .collect())
    }

    /// A new draft, numbered `OPN-<year>-NNNN` in the local year
    /// (`utc_offset_minutes` east of UTC).
    pub fn create_opname(
        &self,
        note: &str,
        utc_offset_minutes: i32,
    ) -> Result<OpnameDto, InventoryError> {
        let note = optional_text(note, "note", STOCK_NOTE_MAX)?;
        let now = self.clock.now_unix_ms();
        let id = self.repo.atomically(|| {
            let tx = self.repo.tx();
            let year = local_year(now, utc_offset_minutes);
            let sequence = opnames::last_sequence(tx, year)? + 1;
            let row = OpnameRow {
                id: OpnameId::new(),
                number: format!("OPN-{year}-{sequence:04}"),
                posted: false,
                note,
                created_at_ms: now,
                posted_at_ms: None,
                version: 1,
            };
            opnames::insert(tx, self.repo.audit(), &row)?;
            Ok::<_, InventoryError>(row.id)
        })?;
        self.get_opname(&id.to_string())
    }

    /// The opname with its lines: every item while a draft, the counted
    /// items as posted afterwards.
    pub fn get_opname(&self, id: &str) -> Result<OpnameDto, InventoryError> {
        let tx = self.repo.tx();
        let row = self.opname(id)?;
        let saved = opnames::lines(tx, row.id)?;
        let lines = if row.posted {
            saved
                .into_iter()
                .map(|line| {
                    let system = line.system.unwrap_or_default();
                    OpnameLineDto {
                        item_id: line.item_id,
                        item_code: line.item_code.unwrap_or_default(),
                        item_name: line.item_name.unwrap_or_default(),
                        item_category: line.item_category.unwrap_or_default(),
                        uom: line.uom.unwrap_or_default(),
                        on_hand: system.units(),
                        counted: Some(line.counted.units()),
                        difference: Some(Qty(line.counted.0 - system.0).units()),
                    }
                })
                .collect()
        } else {
            self.repo
                .all()?
                .into_iter()
                .map(|item| {
                    let counted = saved
                        .iter()
                        .find(|line| line.item_id == item.id.to_string())
                        .map(|line| line.counted);
                    OpnameLineDto {
                        item_id: item.id.to_string(),
                        item_code: item.code.as_str().to_owned(),
                        item_name: item.name.as_str().to_owned(),
                        item_category: item.category.as_str().to_owned(),
                        uom: item.uom.clone(),
                        on_hand: item.on_hand.units(),
                        counted: counted.map(Qty::units),
                        difference: counted.map(|c| Qty(c.0 - item.on_hand.0).units()),
                    }
                })
                .collect()
        };
        Ok(OpnameDto {
            id: row.id.to_string(),
            number: row.number,
            status: status(row.posted),
            note: row.note,
            created_at_ms: row.created_at_ms as f64,
            posted_at_ms: row.posted_at_ms.map(|ms| ms as f64),
            lines,
            version: row.version as f64,
        })
    }

    /// Replaces a draft's note and counted items.
    pub fn save_opname(&self, id: &str, input: OpnameInput) -> Result<(), InventoryError> {
        let note = optional_text(&input.note, "note", STOCK_NOTE_MAX)?;
        self.repo.atomically(|| {
            let row = self.draft(id)?;
            let mut lines = Vec::with_capacity(input.lines.len());
            for line in &input.lines {
                let item_id = item_id(&line.item_id)?;
                let Some(item) = self.repo.find(item_id)? else {
                    continue;
                };
                let counted =
                    Qty::from_units(line.counted, uom_allows_decimals(&item.uom), "counted")?;
                if !lines.iter().any(|(id, _)| *id == item_id) {
                    lines.push((item_id, counted));
                }
            }
            match opnames::save_draft(
                self.repo.tx(),
                self.repo.audit(),
                row.id,
                &note,
                &lines,
                expected_version(input.expected_version),
            )? {
                Saved::Done => Ok(()),
                Saved::Stale => Err(InventoryError::VersionConflict),
            }
        })
    }

    /// Posts a draft: each counted item whose count differs from its stock
    /// gets an Opname movement (valued at its average cost); the lines keep
    /// the stock as it was, and the opname can no longer change.
    pub fn post_opname(&self, id: &str) -> Result<OpnamePosted, InventoryError> {
        self.repo.atomically(|| {
            let tx = self.repo.tx();
            let audit = self.repo.audit();
            let row = self.draft(id)?;
            let opname_id = row.id.to_string();
            let mut net_value = 0i128;
            for line in opnames::lines(tx, row.id)? {
                let item = match line.item_id.parse() {
                    Ok(item_id) => self.repo.find_locked(item_id)?,
                    Err(_) => None,
                };
                let Some(item) = item else {
                    opnames::drop_line(tx, row.id, &line.item_id)?;
                    continue;
                };
                opnames::snapshot_line(tx, audit, row.id, &item)?;
                let delta = line.counted.0 - item.on_hand.0;
                if delta != 0 {
                    let moved = self.move_stock(
                        &item,
                        MovementKind::Opname,
                        delta,
                        Pricing::AtAverage,
                        &Source {
                            reference: &row.number,
                            ref_kind: Some("opname"),
                            ref_id: Some(&opname_id),
                            note: "",
                        },
                    )?;
                    net_value += i128::from(moved.value.0);
                }
            }
            let net_value_sen =
                i64::try_from(net_value).map_err(|_| InventoryError::StockOverflow)?;
            opnames::mark_posted(tx, audit, row.id, self.clock.now_unix_ms())?;
            Ok(OpnamePosted {
                number: row.number,
                net_value_sen,
            })
        })
    }

    /// Deletes a draft; a posted opname stays.
    pub fn delete_opname(&self, id: &str) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let row = self.draft(id)?;
            Ok(opnames::delete(self.repo.tx(), row.id)?)
        })
    }

    fn opname(&self, id: &str) -> Result<OpnameRow, InventoryError> {
        let id: OpnameId = id.parse().map_err(|_| InventoryError::OpnameNotFound)?;
        opnames::find(self.repo.tx(), id)?.ok_or(InventoryError::OpnameNotFound)
    }

    /// The draft opname with its row locked.
    fn draft(&self, id: &str) -> Result<OpnameRow, InventoryError> {
        let id: OpnameId = id.parse().map_err(|_| InventoryError::OpnameNotFound)?;
        let row =
            opnames::find_locked(self.repo.tx(), id)?.ok_or(InventoryError::OpnameNotFound)?;
        if row.posted {
            return Err(InventoryError::OpnamePosted);
        }
        Ok(row)
    }
}

fn status(posted: bool) -> OpnameStatus {
    if posted {
        OpnameStatus::Posted
    } else {
        OpnameStatus::Draft
    }
}
