//! QC for an official batch after its first print starts.
//!
//! Core must supply authenticated actors and authoritative manifest data. Apply each
//! command in the transaction that protects the batch from concurrent fulfillment.
//! Legacy projects do not use this policy.

use std::{collections::HashSet, time::SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub id: String,
    pub qr_uid: Option<String>,
}

/// One physical print attempt for a row of the official manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub manifest_version: u32,
    pub row: u32,
    pub attempt: u32,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Passed,
    Failed { reason: String },
}

/// Core loads this record from verified destruction evidence, using its stored
/// batch, unit and attempt rather than values supplied with the reprint request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestructionRecord {
    pub id: String,
    pub batch_id: String,
    pub unit_id: String,
    pub attempt: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recovery {
    Reuse {
        destruction_record: DestructionRecord,
    },
    Replace {
        reason: String,
        issued_unit: Unit,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchReview {
    pub batch_id: String,
    pub manifest_version: u32,
    pub qc_revision: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    PrintStarted,
    Inspected {
        target: Target,
        finding: Finding,
    },
    ReprintApproved {
        target: Target,
        destruction_record: DestructionRecord,
    },
    ReplacementApproved {
        target: Target,
        issued_unit: Unit,
        reason: String,
    },
    ReprintStarted {
        target: Target,
    },
    BatchPassed {
        unit_count: usize,
        qc_revision: usize,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub actor: String,
    pub at: SystemTime,
    pub manifest_version: u32,
    pub action: Action,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidInput,
    InvalidDestructionRecord,
    Forbidden,
    StaleTarget,
    StaleReview,
    WrongState,
    DuplicateUnit,
}

/// The permission must come from Core for this batch, not from the client.
#[derive(Clone, Copy)]
pub struct Inspector<'a> {
    pub actor: &'a str,
    pub can_qc: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Printed,
    Passed,
    Failed,
    ReprintApproved,
}

struct Row {
    unit: Unit,
    attempt: u32,
    state: State,
}

pub struct BatchQc {
    batch_id: String,
    manifest_version: u32,
    rows: Vec<Row>,
    unit_ids: HashSet<String>,
    qr_uids: HashSet<String>,
    printers: HashSet<String>,
    inspectors: HashSet<String>,
    used_destruction_records: HashSet<String>,
    audit: Vec<AuditEntry>,
    passed: bool,
}

impl BatchQc {
    /// Rows must be in manifest order.
    pub fn new(
        batch_id: &str,
        manifest_version: u32,
        units: Vec<Unit>,
        printer: &str,
        at: SystemTime,
    ) -> Result<Self, Error> {
        if batch_id.trim().is_empty()
            || manifest_version == 0
            || units.is_empty()
            || printer.trim().is_empty()
        {
            return Err(Error::InvalidInput);
        }
        let mut batch = Self {
            batch_id: batch_id.to_owned(),
            manifest_version,
            rows: Vec::with_capacity(units.len()),
            unit_ids: HashSet::new(),
            qr_uids: HashSet::new(),
            printers: HashSet::from([printer.to_owned()]),
            inspectors: HashSet::new(),
            used_destruction_records: HashSet::new(),
            audit: Vec::new(),
            passed: false,
        };
        for unit in units {
            batch.register_unit(&unit)?;
            batch.rows.push(Row {
                unit,
                attempt: 1,
                state: State::Printed,
            });
        }
        batch.record(printer, at, Action::PrintStarted);
        Ok(batch)
    }

    pub fn target(&self, row: u32) -> Option<Target> {
        let slot = self.rows.get(row.checked_sub(1)? as usize)?;
        Some(Target {
            manifest_version: self.manifest_version,
            row,
            attempt: slot.attempt,
            unit: slot.unit.clone(),
        })
    }

    pub fn inspect(
        &mut self,
        inspector: Inspector<'_>,
        target: Target,
        finding: Finding,
        at: SystemTime,
    ) -> Result<(), Error> {
        self.check_inspector(inspector)?;
        let index = self.index(&target)?;
        let row = &mut self.rows[index];
        row.state = match (&finding, row.state) {
            (Finding::Passed, State::Printed) => State::Passed,
            (Finding::Failed { reason }, State::Printed | State::Passed)
                if !reason.trim().is_empty() =>
            {
                State::Failed
            }
            _ => return Err(Error::WrongState),
        };
        self.passed = false;
        self.record_qc(inspector.actor, at, Action::Inspected { target, finding });
        Ok(())
    }

    /// For an uncertain disposition, Core revokes the old credential and issues
    /// the globally unique replacement in the same transaction. The row and its
    /// sequence number stay with the original order slot.
    pub fn approve_recovery(
        &mut self,
        inspector: Inspector<'_>,
        target: Target,
        recovery: Recovery,
        at: SystemTime,
    ) -> Result<Target, Error> {
        self.check_inspector(inspector)?;
        let index = self.index(&target)?;
        if self.rows[index].state != State::Failed {
            return Err(Error::WrongState);
        }
        let attempt = target.attempt.checked_add(1).ok_or(Error::InvalidInput)?;
        let row = target.row;
        let action = match recovery {
            Recovery::Reuse { destruction_record } => {
                if destruction_record.id.trim().is_empty()
                    || destruction_record.batch_id != self.batch_id
                    || destruction_record.unit_id != target.unit.id
                    || destruction_record.attempt != target.attempt
                    || !self
                        .used_destruction_records
                        .insert(destruction_record.id.clone())
                {
                    return Err(Error::InvalidDestructionRecord);
                }
                Action::ReprintApproved {
                    target,
                    destruction_record,
                }
            }
            Recovery::Replace {
                reason,
                issued_unit,
            } => {
                if reason.trim().is_empty()
                    || issued_unit.qr_uid.is_some() != self.rows[index].unit.qr_uid.is_some()
                {
                    return Err(Error::InvalidInput);
                }
                let version = self
                    .manifest_version
                    .checked_add(1)
                    .ok_or(Error::InvalidInput)?;
                self.register_unit(&issued_unit)?;
                self.manifest_version = version;
                self.rows[index].unit = issued_unit.clone();
                Action::ReplacementApproved {
                    target,
                    issued_unit,
                    reason,
                }
            }
        };
        self.rows[index].attempt = attempt;
        self.rows[index].state = State::ReprintApproved;
        self.record_qc(inspector.actor, at, action);
        Ok(Target {
            manifest_version: self.manifest_version,
            row,
            attempt,
            unit: self.rows[index].unit.clone(),
        })
    }

    /// Core verifies the operator's print permission before calling this.
    /// Consume QC approval before Studio can expose a printable copy. An
    /// uncertain print must go back through QC before another copy is released.
    pub fn start_reprint(
        &mut self,
        printer: &str,
        target: Target,
        at: SystemTime,
    ) -> Result<(), Error> {
        if printer.trim().is_empty() {
            return Err(Error::InvalidInput);
        }
        if self.inspectors.contains(printer) {
            return Err(Error::Forbidden);
        }
        let index = self.index(&target)?;
        let row = &mut self.rows[index];
        if row.state != State::ReprintApproved {
            return Err(Error::WrongState);
        }
        row.state = State::Printed;
        self.printers.insert(printer.to_owned());
        self.record(printer, at, Action::ReprintStarted { target });
        Ok(())
    }

    /// Send this version with the findings presented to the batch reviewer.
    pub fn review_version(&self) -> BatchReview {
        BatchReview {
            batch_id: self.batch_id.clone(),
            manifest_version: self.manifest_version,
            qc_revision: self.audit.len(),
        }
    }

    pub fn pass_batch(
        &mut self,
        inspector: Inspector<'_>,
        reviewed: BatchReview,
        at: SystemTime,
    ) -> Result<(), Error> {
        self.check_inspector(inspector)?;
        if reviewed.batch_id != self.batch_id
            || reviewed.manifest_version != self.manifest_version
            || reviewed.qc_revision != self.audit.len()
        {
            return Err(Error::StaleReview);
        }
        if self.passed || self.rows.iter().any(|row| row.state != State::Passed) {
            return Err(Error::WrongState);
        }
        self.passed = true;
        self.record_qc(
            inspector.actor,
            at,
            Action::BatchPassed {
                unit_count: self.rows.len(),
                qc_revision: reviewed.qc_revision,
            },
        );
        Ok(())
    }

    /// QC gate for shipment and eventual activation. Activation also requires
    /// the order's independent receipt checks.
    pub fn passed_units(&self) -> Option<impl Iterator<Item = &Unit>> {
        self.passed.then(|| self.rows.iter().map(|row| &row.unit))
    }

    pub fn audit(&self) -> &[AuditEntry] {
        &self.audit
    }

    fn index(&self, target: &Target) -> Result<usize, Error> {
        let index = target.row.checked_sub(1).ok_or(Error::StaleTarget)? as usize;
        let current = self.rows.get(index).ok_or(Error::StaleTarget)?;
        if target.manifest_version != self.manifest_version
            || target.attempt != current.attempt
            || target.unit != current.unit
        {
            return Err(Error::StaleTarget);
        }
        Ok(index)
    }

    fn check_inspector(&self, inspector: Inspector<'_>) -> Result<(), Error> {
        if !inspector.can_qc
            || inspector.actor.trim().is_empty()
            || self.printers.contains(inspector.actor)
        {
            return Err(Error::Forbidden);
        }
        Ok(())
    }

    fn register_unit(&mut self, unit: &Unit) -> Result<(), Error> {
        if unit.id.trim().is_empty()
            || unit
                .qr_uid
                .as_ref()
                .is_some_and(|uid| uid.trim().is_empty())
        {
            return Err(Error::InvalidInput);
        }
        if self.unit_ids.contains(&unit.id)
            || unit
                .qr_uid
                .as_ref()
                .is_some_and(|uid| self.qr_uids.contains(uid))
        {
            return Err(Error::DuplicateUnit);
        }
        self.unit_ids.insert(unit.id.clone());
        self.qr_uids.extend(unit.qr_uid.iter().cloned());
        Ok(())
    }

    fn record(&mut self, actor: &str, at: SystemTime, action: Action) {
        self.audit.push(AuditEntry {
            actor: actor.to_owned(),
            at,
            manifest_version: self.manifest_version,
            action,
        });
    }

    fn record_qc(&mut self, actor: &str, at: SystemTime, action: Action) {
        self.inspectors.insert(actor.to_owned());
        self.record(actor, at, action);
    }
}
