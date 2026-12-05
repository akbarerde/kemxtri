//! Rules for confirming a complete wristband order and releasing its stock.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;

pub const CODE_LIFETIME_MS: i64 = 15 * 60 * 1_000;
pub const RESEND_COOLDOWN_MS: i64 = 60 * 1_000;
pub const MAX_CODE_ATTEMPTS: u8 = 5;
pub const FAILED_ATTEMPT_WINDOW_MS: i64 = 15 * 60 * 1_000;
pub const MAX_ORDER_FAILURES_IN_WINDOW: u32 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub organizer_id: String,
    pub activity_id: String,
    pub order_id: String,
}

pub struct ReceiverAccess<'a> {
    pub scope: &'a Scope,
    pub actor_id: &'a str,
    pub can_activate: bool,
    pub has_verified_email: bool,
}

pub struct ReceiverAssignment<'a> {
    pub scope: &'a Scope,
    pub can_assign: bool,
    pub receiver_id: &'a str,
    pub receiver_can_activate: bool,
}

pub struct Order<'a> {
    pub scope: &'a Scope,
    pub receiver_id: &'a str,
    pub order_confirmed: bool,
    /// Monotonic across designation, allocations and changes to reconciled receipt evidence.
    /// Storage damage reports and changes that touch only storage replacements, including
    /// revoking their batch or UID, leave it unchanged.
    pub receipt_revision: u64,
    /// The stored review of the entire order.
    pub review: Option<ReceiptReview<'a>>,
    /// Unresolved receipt discrepancies for retained items. Storage damage reported after
    /// a fit receipt is a separate F04-08 case and does not set this.
    pub has_open_discrepancy: bool,
    pub items: &'a BTreeMap<String, Item>,
    pub batches: &'a BTreeMap<String, Batch>,
    /// One current row per physical unit, resolved from authoritative shipment inspections,
    /// allocations and the credential registry. Tracking status is independent.
    pub units: &'a [Unit],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReceiptReview<'a> {
    pub scope: &'a Scope,
    pub receiver_id: &'a str,
    pub receipt_revision: u64,
}

pub struct Item {
    pub quantity: u32,
    pub cancelled: bool,
    pub requires_qr: bool,
}

pub struct Batch {
    pub item_id: String,
    pub state: BatchState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchState {
    Pending,
    InactiveQcPassed,
    Active,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalState {
    AwaitingFitReceipt,
    ReceivedFit,
    /// Recorded as received fit, then damaged while the organizer stored it before
    /// confirmation. It stays in the order's receipt count and is never activated;
    /// its batch still activates with the order.
    /// A defect found at receipt, or a corrected inspection, is `Unavailable` instead.
    DamagedInStorage,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    None,
    Inactive,
    Active,
    Revoked,
}

pub struct Unit {
    pub id: String,
    pub batch_id: String,
    pub physical: PhysicalState,
    pub credential: Credential,
    /// Supplied by an F04-08 case to replace storage damage. The damaged original already
    /// counts, so the order confirmation neither counts nor activates this unit.
    pub storage_replacement: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ActivationPlan<'a> {
    pub batch_ids: BTreeSet<&'a str>,
    pub unit_ids: Vec<&'a str>,
}

pub struct Challenge<'a> {
    pub id: &'a str,
    pub scope: &'a Scope,
    pub receiver_id: &'a str,
    pub receipt_revision: u64,
    pub issued_at_ms: i64,
    pub failed_attempts: u8,
}

#[derive(PartialEq, Eq)]
pub struct Operation<'a> {
    pub key: &'a str,
    /// Protected, server-computed fingerprint of challenge ID and submitted code.
    pub fingerprint: &'a [u8],
}

pub struct Confirmation<'a> {
    pub id: &'a str,
    pub scope: &'a Scope,
    pub receiver_id: &'a str,
    pub operation: Operation<'a>,
}

pub struct ConfirmationRequest<'a> {
    pub operation: Operation<'a>,
    pub challenge_id: &'a str,
    pub code: &'a str,
}

pub struct ChallengeState<'a> {
    /// Most recently issued challenge for the order, including invalidated challenges
    /// for the resend cooldown. Only the current revision can confirm.
    pub latest: Option<&'a Challenge<'a>>,
    /// Persisted order-wide failures in (now - FAILED_ATTEMPT_WINDOW_MS, now],
    /// including previous challenges and receivers. A transport retry counts once.
    pub recent_failures: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfirmationDecision<'a> {
    Activate(ActivationPlan<'a>),
    Replay(&'a str),
    RecordFailedAttempt,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum ActivationError {
    #[error("actor cannot confirm receipt for this order")]
    Forbidden,
    #[error("the current receiver must review the entire order")]
    ReviewRequired,
    #[error("the order is not ready for receipt confirmation")]
    OrderNotReady,
    #[error("the order has an unresolved receipt discrepancy")]
    OpenDiscrepancy,
    #[error("an item is missing its exact quantity of eligible units")]
    IncompleteReceipt,
    #[error("the physical unit or batch projection is inconsistent")]
    InvalidStock,
    #[error("receipt has already been confirmed")]
    AlreadyConfirmed,
    #[error("the operation id was used with different parameters")]
    OperationConflict,
    #[error("the resend cooldown has not elapsed")]
    ResendCooldown,
    #[error("the challenge is absent, expired or superseded")]
    InvalidChallenge,
    #[error("the new code must have exactly six ASCII digits")]
    InvalidNewCode,
    #[error("the new code matches a recent code for this order")]
    RecentCodeReuse,
    #[error("the challenge or order attempt limit is reached")]
    AttemptLimit,
}

/// Project stock from the trusted, reconciled order snapshot during the confirmation transaction.
fn activation_plan<'a>(order: &Order<'a>) -> Result<ActivationPlan<'a>, ActivationError> {
    if !order.order_confirmed || order.items.values().all(|item| item.cancelled) {
        return Err(ActivationError::OrderNotReady);
    }
    if order.has_open_discrepancy {
        return Err(ActivationError::OpenDiscrepancy);
    }

    let mut seen = BTreeSet::new();
    let mut by_item = BTreeMap::new();
    let mut plan = ActivationPlan {
        batch_ids: BTreeSet::new(),
        unit_ids: Vec::new(),
    };
    for unit in order.units {
        let batch = order
            .batches
            .get(&unit.batch_id)
            .ok_or(ActivationError::InvalidStock)?;
        let item = order
            .items
            .get(&batch.item_id)
            .ok_or(ActivationError::InvalidStock)?;
        if !seen.insert(&unit.id) {
            return Err(ActivationError::InvalidStock);
        }
        let damaged_in_storage = unit.physical == PhysicalState::DamagedInStorage;
        if item.cancelled
            || unit.storage_replacement
            || batch.state == BatchState::Revoked
            || !(damaged_in_storage || unit.physical == PhysicalState::ReceivedFit)
            // The storage report may already have revoked the damaged UID.
            || (!damaged_in_storage && unit.credential == Credential::Revoked)
        {
            continue;
        }
        let expected = if !item.requires_qr {
            Credential::None
        } else if damaged_in_storage && unit.credential == Credential::Revoked {
            Credential::Revoked
        } else {
            Credential::Inactive
        };
        if batch.state != BatchState::InactiveQcPassed || unit.credential != expected {
            return Err(ActivationError::InvalidStock);
        }

        *by_item.entry(batch.item_id.as_str()).or_insert(0usize) += 1;
        plan.batch_ids.insert(unit.batch_id.as_str());
        if !damaged_in_storage {
            plan.unit_ids.push(unit.id.as_str());
        }
    }
    if order.items.iter().any(|(id, item)| {
        !item.cancelled
            && (item.quantity == 0
                || by_item.get(id.as_str()).copied() != Some(item.quantity as usize))
    }) {
        return Err(ActivationError::IncompleteReceipt);
    }
    Ok(plan)
}

fn authorize(order: &Order<'_>, access: &ReceiverAccess<'_>) -> Result<(), ActivationError> {
    if order.scope != access.scope
        || access.actor_id.is_empty()
        || order.receiver_id != access.actor_id
        || !access.can_activate
        || !access.has_verified_email
    {
        return Err(ActivationError::Forbidden);
    }
    Ok(())
}

fn current_review<'a>(order: &Order<'a>) -> ReceiptReview<'a> {
    ReceiptReview {
        scope: order.scope,
        receiver_id: order.receiver_id,
        receipt_revision: order.receipt_revision,
    }
}

fn require_review(order: &Order<'_>) -> Result<(), ActivationError> {
    if order.review != Some(current_review(order)) {
        return Err(ActivationError::ReviewRequired);
    }
    Ok(())
}

/// Use the revision presented to the receiver. Check and persist the review together
/// under the order lock, with the receiver identity derived from the authenticated session.
pub fn check_review<'a>(
    order: &Order<'a>,
    access: &ReceiverAccess<'_>,
    displayed_revision: u64,
) -> Result<ReceiptReview<'a>, ActivationError> {
    authorize(order, access)?;
    if displayed_revision != order.receipt_revision {
        return Err(ActivationError::ReviewRequired);
    }
    Ok(current_review(order))
}

/// On a changed assignment, Core must update the receiver and revision and audit the change
/// under the same order lock used by confirmation. Repeating the same assignment is a no-op.
pub fn check_assignment(
    order: &Order<'_>,
    assignment: &ReceiverAssignment<'_>,
    confirmation_exists: bool,
) -> Result<(), ActivationError> {
    if order.scope != assignment.scope
        || !assignment.can_assign
        || assignment.receiver_id.is_empty()
        || !assignment.receiver_can_activate
    {
        return Err(ActivationError::Forbidden);
    }
    if confirmation_exists {
        return Err(ActivationError::AlreadyConfirmed);
    }
    if !order.order_confirmed || order.items.values().all(|item| item.cancelled) {
        return Err(ActivationError::OrderNotReady);
    }
    Ok(())
}

/// Apply to a fresh issuance under the order lock after resolving transport idempotency.
/// Run `check_new_code` on the generated candidate before persisting the issue.
/// Persist the verifier and delivery job together. A new issue supersedes the previous one.
pub fn check_issue(
    order: &Order<'_>,
    access: &ReceiverAccess<'_>,
    confirmation_exists: bool,
    challenges: &ChallengeState<'_>,
    now_ms: i64,
) -> Result<(), ActivationError> {
    authorize(order, access)?;
    if confirmation_exists {
        return Err(ActivationError::AlreadyConfirmed);
    }
    require_review(order)?;
    if challenges.recent_failures >= MAX_ORDER_FAILURES_IN_WINDOW {
        return Err(ActivationError::AttemptLimit);
    }
    if let Some(last) = challenges.latest {
        if last.scope != order.scope {
            return Err(ActivationError::InvalidChallenge);
        }
        if now_ms.saturating_sub(last.issued_at_ms) < RESEND_COOLDOWN_MS {
            return Err(ActivationError::ResendCooldown);
        }
    }
    activation_plan(order)?;
    Ok(())
}

fn valid_code(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|digit| digit.is_ascii_digit())
}

/// Reject reuse against every recent issuance for this order, including invalidated challenges.
/// Load their protected verifiers and check the candidate under the order lock before issuing it.
pub fn check_new_code(
    scope: &Scope,
    code: &str,
    history: &[Challenge<'_>],
    now_ms: i64,
    mut matches_code: impl FnMut(&Challenge<'_>, &str) -> bool,
) -> Result<(), ActivationError> {
    if !valid_code(code) {
        return Err(ActivationError::InvalidNewCode);
    }
    if history.iter().any(|prior| {
        prior.scope == scope
            && now_ms.saturating_sub(prior.issued_at_ms) < CODE_LIFETIME_MS
            && matches_code(prior, code)
    }) {
        return Err(ActivationError::RecentCodeReuse);
    }
    Ok(())
}

/// Serialize confirmation with designation, allocation, inspection corrections and revocations
/// under the same order lock. Require the expected revision and pre-activation stock states
/// when writing the plan. Roll back if a planned batch or credential has changed.
/// A storage damage report takes the same lock but leaves the revision, review and challenge
/// in place. Confirmation reads it and leaves the damaged unit out of the plan, so each
/// planned unit must still be `ReceivedFit` when the plan is written. A report that commits
/// after confirmation follows the post-activation path and handles an active credential.
/// Revoking a storage replacement's batch or UID takes the lock without raising the revision
/// either.
/// Verify against the protected verifier of the latest challenge. Commit failure counters and
/// their idempotency outcome on failure. On success commit the code consumption, confirmation,
/// activation plan and outbox together. That confirmation transaction also calls the F04-08
/// `activate_replacements` and stores its audit record and held units. A replay does not
/// write stock, audit or outbox again.
pub fn confirm<'a>(
    order: &Order<'a>,
    access: &ReceiverAccess<'_>,
    prior: Option<&Confirmation<'a>>,
    request: &ConfirmationRequest<'_>,
    challenges: &ChallengeState<'_>,
    now_ms: i64,
    verify: impl FnOnce(&Challenge<'_>, &str) -> bool,
) -> Result<ConfirmationDecision<'a>, ActivationError> {
    authorize(order, access)?;
    if let Some(prior) = prior {
        if prior.scope != order.scope || prior.receiver_id != access.actor_id {
            return Err(ActivationError::Forbidden);
        }
        if prior.operation.key != request.operation.key {
            return Err(ActivationError::AlreadyConfirmed);
        }
        if prior.operation.fingerprint != request.operation.fingerprint {
            return Err(ActivationError::OperationConflict);
        }
        return Ok(ConfirmationDecision::Replay(prior.id));
    }

    require_review(order)?;
    let challenge = challenges.latest.ok_or(ActivationError::InvalidChallenge)?;
    if challenge.id != request.challenge_id
        || challenge.scope != order.scope
        || challenge.receiver_id != access.actor_id
        || challenge.receipt_revision != order.receipt_revision
        || !(0..CODE_LIFETIME_MS).contains(&now_ms.saturating_sub(challenge.issued_at_ms))
    {
        return Err(ActivationError::InvalidChallenge);
    }
    if challenge.failed_attempts >= MAX_CODE_ATTEMPTS
        || challenges.recent_failures >= MAX_ORDER_FAILURES_IN_WINDOW
    {
        return Err(ActivationError::AttemptLimit);
    }
    let plan = activation_plan(order)?;
    let code = request.code;
    if !valid_code(code) || !verify(challenge, code) {
        return Ok(ConfirmationDecision::RecordFailedAttempt);
    }
    Ok(ConfirmationDecision::Activate(plan))
}

/// A confirmed unit contributes to exchange stock only within its own Activity's projection.
/// Ticket binding and access grants are created by Ticketing after exchange.
pub fn ready_for_exchange(
    receipt_confirmed: bool,
    item: &Item,
    batch: BatchState,
    unit: &Unit,
    bound_to_ticket: bool,
) -> bool {
    receipt_confirmed
        && !item.cancelled
        && item.requires_qr
        && batch == BatchState::Active
        && unit.physical == PhysicalState::ReceivedFit
        && unit.credential == Credential::Active
        && !bound_to_ticket
}
