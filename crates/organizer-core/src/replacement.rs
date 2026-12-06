//! Pre-confirmation follow-up decisions over receipt and allocation snapshots.

use std::collections::{BTreeMap, HashMap, HashSet};

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscrepancyScope {
    pub organizer_id: String,
    pub activity_id: String,
    pub order_id: String,
    pub shipment_id: String,
    pub item_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionStatus {
    Fit,
    Missing,
    Damaged,
    Excess,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginRow {
    pub manifest_id: String,
    pub row: u32,
    pub uid: Option<String>,
    pub status: InspectionStatus,
}

pub struct Discrepancy {
    pub scope: DiscrepancyScope,
    pub report_id: String,
    pub revision: u32,
    pub complete: bool,
    pub receipt_confirmed: bool,
    pub has_qr: bool,
    /// Keys are persistent unit IDs. Unmatched QR scans alone cannot establish a Missing row.
    pub rows: BTreeMap<String, OriginRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageStatus {
    Scheduled,
    InTransit,
    ReceivedFit,
    Inactive,
}

pub struct Coverage {
    pub origin_scope: DiscrepancyScope,
    pub origin_unit_id: String,
    pub status: CoverageStatus,
}

pub struct ApprovalAccess<'a> {
    pub scope: &'a DiscrepancyScope,
    pub actor_id: &'a str,
    pub can_approve: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    Return,
    Destroy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KemxtriCosts {
    pub wristbands_idr: u64,
    pub shipping_idr: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub operation_id: String,
    pub report_id: String,
    pub report_revision: u32,
    pub units: BTreeMap<String, Option<Disposition>>,
    pub costs: KemxtriCosts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedUnit {
    pub unit_id: String,
    pub uid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub origin_unit_id: String,
    pub origin: OriginRow,
    pub issued: IssuedUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub scope: DiscrepancyScope,
    pub request: ApprovalRequest,
    pub approved_by: String,
    pub approved_at_ms: i64,
    pub replacements: Vec<Replacement>,
}

impl Approval {
    pub fn revoked_uids(&self) -> impl Iterator<Item = &str> {
        self.replacements
            .iter()
            .filter_map(|unit| unit.origin.uid.as_deref())
    }

    pub fn organizer_charge_idr(&self) -> u64 {
        0
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApprovalDecision<'a> {
    Record(Box<Approval>),
    Replay(&'a Approval),
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum ApprovalError {
    #[error("actor has no access to approve follow-ups for this item")]
    Forbidden,
    #[error("invalid follow-up operation id")]
    InvalidOperationId,
    #[error("operation id already used for a different follow-up approval")]
    OperationConflict,
    #[error("the discrepancy report is incomplete or its identity or revision changed")]
    ReportNotReady,
    #[error("the order receipt has already been confirmed")]
    ReceiptConfirmed,
    #[error("select at least one confirmed discrepancy unit without coverage")]
    InvalidSelection,
    #[error("the selected unit cannot be traced to a manifest row and its expected QR mode")]
    InvalidOrigin,
    #[error("damaged units require a return or destruction instruction")]
    InvalidDisposition,
    #[error("replacement unit or UID is invalid or has already been used")]
    InvalidReplacement,
}

/// Coverage must point to the affected unit and shipment, even if the report ID changes.
/// A later shipment of the planned balance counts only when Fulfillment makes that link.
pub fn uncovered_units<'a>(
    report: &'a Discrepancy,
    coverage: &[Coverage],
    history: &[Approval],
) -> impl Iterator<Item = (&'a String, &'a OriginRow)> {
    let mut covered = HashSet::new();
    for allocation in coverage.iter().filter(|allocation| {
        allocation.origin_scope == report.scope && allocation.status != CoverageStatus::Inactive
    }) {
        covered.insert(allocation.origin_unit_id.clone());
    }
    // A second report or allocation of the same physical unit cannot authorize another replacement.
    for prior in history
        .iter()
        .filter(|prior| same_item(&prior.scope, &report.scope))
    {
        covered.extend(
            prior
                .replacements
                .iter()
                .map(|unit| unit.origin_unit_id.clone()),
        );
    }
    report.rows.iter().filter(move |(id, origin)| {
        report.complete
            && !report.receipt_confirmed
            && matches!(
                origin.status,
                InspectionStatus::Missing | InspectionStatus::Damaged
            )
            && !covered.contains(*id)
    })
}

fn same_item(a: &DiscrepancyScope, b: &DiscrepancyScope) -> bool {
    a.organizer_id == b.organizer_id
        && a.activity_id == b.activity_id
        && a.order_id == b.order_id
        && a.item_id == b.item_id
}

/// Core must authorize the actor and serialize writes for the item. Issue globally unused,
/// inactive credentials and persist approval, revocation and allocation in the same transaction.
/// Use the persisted approval identity for allocation retries. `issue` is skipped on replay.
pub fn approve<'a, E: From<ApprovalError>>(
    access: &ApprovalAccess<'_>,
    report: &Discrepancy,
    request: ApprovalRequest,
    coverage: &[Coverage],
    history: &'a [Approval],
    now_ms: i64,
    mut issue: impl FnMut(&str, &OriginRow) -> Result<IssuedUnit, E>,
) -> Result<ApprovalDecision<'a>, E> {
    if !access.can_approve || access.actor_id.is_empty() || access.scope != &report.scope {
        return Err(ApprovalError::Forbidden.into());
    }
    if request.operation_id.is_empty()
        || request.operation_id.len() > 128
        || !request
            .operation_id
            .bytes()
            .all(|byte| byte.is_ascii_graphic())
    {
        return Err(ApprovalError::InvalidOperationId.into());
    }
    let history_for_item = || {
        history
            .iter()
            .filter(|prior| same_item(&prior.scope, &report.scope))
    };
    if let Some(prior) =
        history_for_item().find(|prior| prior.request.operation_id == request.operation_id)
    {
        return if prior.scope == report.scope
            && request.report_id == report.report_id
            && prior.approved_by == access.actor_id
            && prior.request == request
        {
            Ok(ApprovalDecision::Replay(prior))
        } else {
            Err(ApprovalError::OperationConflict.into())
        };
    }
    if !report.complete
        || request.report_id != report.report_id
        || request.report_revision != report.revision
    {
        return Err(ApprovalError::ReportNotReady.into());
    }
    if report.receipt_confirmed {
        return Err(ApprovalError::ReceiptConfirmed.into());
    }
    let available: BTreeMap<_, _> = uncovered_units(report, coverage, history).collect();
    if request.units.is_empty() || request.units.keys().any(|id| !available.contains_key(id)) {
        return Err(ApprovalError::InvalidSelection.into());
    }
    let mut manifest_rows = HashMap::new();
    let mut manifest_uids = HashMap::new();
    for row in report.rows.values() {
        *manifest_rows
            .entry((&row.manifest_id, row.row))
            .or_insert(0usize) += 1;
        if let Some(uid) = &row.uid {
            *manifest_uids.entry(uid).or_insert(0usize) += 1;
        }
    }
    for (id, instruction) in &request.units {
        let origin = available[id];
        if id.trim().is_empty()
            || origin.manifest_id.trim().is_empty()
            || origin.row == 0
            || manifest_rows.get(&(&origin.manifest_id, origin.row)) != Some(&1)
            || origin.uid.is_some() != report.has_qr
            || origin
                .uid
                .as_ref()
                .is_some_and(|uid| uid.trim().is_empty() || manifest_uids.get(uid) != Some(&1))
        {
            return Err(ApprovalError::InvalidOrigin.into());
        }
        if (origin.status == InspectionStatus::Damaged) != instruction.is_some() {
            return Err(ApprovalError::InvalidDisposition.into());
        }
    }

    let mut unit_ids: HashSet<_> = report.rows.keys().cloned().collect();
    let mut uids: HashSet<_> = manifest_uids.into_keys().cloned().collect();
    for unit in history_for_item().flat_map(|prior| &prior.replacements) {
        unit_ids.extend([unit.origin_unit_id.clone(), unit.issued.unit_id.clone()]);
        uids.extend(unit.origin.uid.clone());
        uids.extend(unit.issued.uid.clone());
    }
    let mut replacements = Vec::with_capacity(request.units.len());
    for id in request.units.keys() {
        let origin = available[id];
        let issued = issue(id, origin)?;
        if issued.unit_id.trim().is_empty()
            || !unit_ids.insert(issued.unit_id.clone())
            || issued.uid.is_some() != origin.uid.is_some()
            || issued
                .uid
                .as_ref()
                .is_some_and(|uid| uid.trim().is_empty() || !uids.insert(uid.clone()))
        {
            return Err(ApprovalError::InvalidReplacement.into());
        }
        replacements.push(Replacement {
            origin_unit_id: id.clone(),
            origin: origin.clone(),
            issued,
        });
    }
    Ok(ApprovalDecision::Record(Box::new(Approval {
        scope: report.scope.clone(),
        request,
        approved_by: access.actor_id.to_owned(),
        approved_at_ms: now_ms,
        replacements,
    })))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispositionRecord {
    pub action: Disposition,
    pub performed_by: String,
    pub performed_at_ms: i64,
}

/// Core resolves the authorized recipient and the existing record for this approval and unit.
/// A replay retains the first performer and timestamp. Persist at most one execution per unit.
pub fn record_disposition(
    approval: &Approval,
    origin_unit_id: &str,
    completion: DispositionRecord,
    existing: Option<&DispositionRecord>,
) -> Result<DispositionRecord, ApprovalError> {
    if approval.request.units.get(origin_unit_id) != Some(&Some(completion.action))
        || completion.performed_by.is_empty()
        || existing.is_some_and(|record| record.action != completion.action)
    {
        return Err(ApprovalError::InvalidDisposition);
    }
    Ok(existing.cloned().unwrap_or(completion))
}

/// Receipt status for units associated with this approval's allocation by Fulfillment.
/// Count only the current fit entries and exclude units superseded by another approval.
pub fn received_fit_count(
    approval: &Approval,
    allocated_inspections: &BTreeMap<String, InspectionStatus>,
    history: &[Approval],
) -> usize {
    let superseded: HashSet<_> = history
        .iter()
        .filter(|prior| same_item(&prior.scope, &approval.scope))
        .flat_map(|prior| prior.replacements.iter().map(|unit| &unit.origin_unit_id))
        .collect();
    approval
        .replacements
        .iter()
        .filter(|unit| {
            allocated_inspections.get(&unit.issued.unit_id) == Some(&InspectionStatus::Fit)
                && !superseded.contains(&unit.issued.unit_id)
        })
        .count()
}
