//! F02-03: the verification queue Console staff work from.
//!
//! A round (F02-02) is one complete submission with its deadline. A lead assigns one
//! reviewer to it. Only that reviewer reads the round's private proofs and records its
//! decision, which lands in `application_decisions` with source `console` and moves the
//! application to the matching status. A round whose deadline passes with no decision
//! gets one alert. Every function checks the staff grant in the transaction that does
//! the work, so a revoked grant stops the next call.
//!
//! Times are WIB (`+07:00`). `now_ms` is the caller's clock in Unix milliseconds, so a
//! test can fix it and a deadline compares against one value for the whole call.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use serde::Serialize;

/// Reads the proofs of assigned rounds and decides them.
pub const REVIEW: &str = "organizers.verification.review";
/// Sees every round and assigns reviewers. Does not read proofs by itself.
pub const ASSIGN: &str = "organizers.verification.assign";

const MAX_REASON_CHARS: usize = 1000;
/// The source recorded on decisions made in Console.
const SOURCE: &str = "console";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Approved,
    RevisionRequired,
    Rejected,
}

impl Outcome {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "approved" => Some(Self::Approved),
            "revision_required" => Some(Self::RevisionRequired),
            "rejected" => Some(Self::Rejected),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::RevisionRequired => "revision_required",
            Self::Rejected => "rejected",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofRef {
    pub id: String,
    pub kind: String,
    pub media_type: String,
    pub size_bytes: i32,
}

/// One round in the queue. Tax and account numbers are masked.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueRound {
    pub application_id: String,
    pub organizer_id: String,
    pub kind: String,
    pub applicant: String,
    pub round: i32,
    /// Where the round stands: `awaiting_assignment`, `in_review` or `decided`.
    pub state: &'static str,
    pub application_status: String,
    pub submitted_at: String,
    pub submitted_at_ms: i64,
    pub review_due_at: String,
    pub review_due_at_ms: i64,
    pub overdue: bool,
    pub alert_raised_at: Option<String>,
    pub reviewer: Option<String>,
    pub assigned_to_me: bool,
    pub outcome: Option<String>,
    pub reason: Option<String>,
    pub decided_at: Option<String>,
    pub masked_tax_id: String,
    pub masked_account_number: String,
    /// Listed only to the assigned reviewer. The bytes come from [`proof`].
    pub proofs: Vec<ProofRef>,
}

/// A recorded decision with who should hear about it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decided {
    pub round: QueueRound,
    /// The organizer's owner account, the one that receives the result.
    pub owner_account: Option<String>,
    /// True when the same decision was already on record.
    pub replayed: bool,
}

fn refused() -> CommandError {
    CommandError::forbidden()
}

fn invalid(field: &str) -> CommandError {
    CommandError::validation(field, Message::new("error.organizer.invalidRequest"))
}

fn conflict(field: &str) -> CommandError {
    CommandError::conflict(field, Message::new("error.conflict"))
}

fn missing() -> CommandError {
    CommandError::not_found(Message::new("error.organizer.roundNotFound"))
}

/// Whether an active internal account holds `permission`. The grant row is locked for
/// share, so a concurrent revocation waits for this transaction.
fn holds(tx: &Tx<'_>, account: &str, permission: &str) -> Result<bool, CommandError> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM identity.platform_grants g
             JOIN identity.user_refs i ON i.id = g.user_id
             JOIN accounts.users u ON u.id = i.legacy_user_id
             WHERE u.id = $1 AND u.kind = 'internal' AND u.verified AND NOT u.disabled
               AND g.permission = $2 AND g.revoked_at IS NULL
             FOR SHARE OF g, i, u",
            &[&account, &permission],
        )?
        .is_some())
}

fn require(tx: &Tx<'_>, account: &str, permission: &str) -> Result<(), CommandError> {
    if holds(tx, account, permission)? {
        Ok(())
    } else {
        Err(refused())
    }
}

/// A uuid column compared with text the caller sent. Malformed text matches nothing.
const UUID_ARG: &str = "(CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text END)::uuid";

const SELECT_ROUNDS: &str = "
    SELECT r.application_id::text, r.organizer_id::text, a.kind, coalesce(f.name, ''), r.round,
           a.status,
           to_char(r.submitted_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD\"T\"HH24:MI:SS\"+07:00\"'),
           to_char(r.review_due_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD\"T\"HH24:MI:SS\"+07:00\"'),
           d.outcome IS NULL AND r.review_due_at < to_timestamp($2::bigint / 1000.0),
           to_char(al.raised_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD\"T\"HH24:MI:SS\"+07:00\"'),
           ru.name, s.reviewer, d.outcome, d.reason,
           to_char(d.decided_at AT TIME ZONE 'Asia/Jakarta', 'YYYY-MM-DD\"T\"HH24:MI:SS\"+07:00\"'),
           r.masked_tax_id, r.masked_account_number,
           floor(extract(epoch FROM r.submitted_at) * 1000)::bigint,
           floor(extract(epoch FROM r.review_due_at) * 1000)::bigint
    FROM organizers.application_rounds r
    JOIN organizers.applications a ON a.id = r.application_id
    LEFT JOIN organizers.application_forms f ON f.application_id = r.application_id
    LEFT JOIN organizers.round_assignments s
           ON s.application_id = r.application_id AND s.round = r.round
    LEFT JOIN accounts.users ru ON ru.id = s.reviewer
    LEFT JOIN organizers.application_decisions d
           ON d.application_id = r.application_id AND d.round = r.round
          AND d.source_ref = 'console'
    LEFT JOIN organizers.round_alerts al
           ON al.application_id = r.application_id AND al.round = r.round AND al.kind = 'overdue'";

fn round_from(row: &postgres::Row, account: &str, tx: &Tx<'_>) -> Result<QueueRound, CommandError> {
    let application_id: String = row.try_get(0)?;
    let round: i32 = row.try_get(4)?;
    let reviewer_id: Option<String> = row.try_get(11)?;
    let outcome: Option<String> = row.try_get(12)?;
    let assigned_to_me = reviewer_id.as_deref() == Some(account);
    let proofs = if assigned_to_me {
        proofs(tx, &application_id, round)?
    } else {
        Vec::new()
    };
    Ok(QueueRound {
        organizer_id: row.try_get(1)?,
        kind: row.try_get(2)?,
        applicant: row.try_get(3)?,
        state: match (&outcome, &reviewer_id) {
            (Some(_), _) => "decided",
            (None, Some(_)) => "in_review",
            (None, None) => "awaiting_assignment",
        },
        application_status: row.try_get(5)?,
        submitted_at: row.try_get(6)?,
        submitted_at_ms: row.try_get(17)?,
        review_due_at: row.try_get(7)?,
        review_due_at_ms: row.try_get(18)?,
        overdue: row.try_get(8)?,
        alert_raised_at: row.try_get(9)?,
        reviewer: row.try_get(10)?,
        assigned_to_me,
        outcome,
        reason: row.try_get(13)?,
        decided_at: row.try_get(14)?,
        masked_tax_id: row.try_get(15)?,
        masked_account_number: row.try_get(16)?,
        proofs,
        application_id,
        round,
    })
}

/// The proofs a round was submitted with: those current when it was submitted.
fn proofs(tx: &Tx<'_>, application: &str, round: i32) -> Result<Vec<ProofRef>, CommandError> {
    tx.query(
        "SELECT id::text, kind, media_type, size_bytes FROM organizers.application_documents
         WHERE application_id = $1::text::uuid AND submitted_round IS NOT NULL
           AND submitted_round <= $2
           AND (superseded_at IS NULL OR NOT EXISTS (
                SELECT 1 FROM organizers.application_documents newer
                WHERE newer.application_id = application_documents.application_id
                  AND newer.kind = application_documents.kind
                  AND newer.submitted_round IS NOT NULL AND newer.submitted_round <= $2
                  AND newer.uploaded_at > application_documents.uploaded_at))
         ORDER BY kind, uploaded_at",
        &[&application, &round],
    )?
    .iter()
    .map(|row| {
        Ok(ProofRef {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            media_type: row.try_get(2)?,
            size_bytes: row.try_get(3)?,
        })
    })
    .collect()
}

fn one(
    tx: &Tx<'_>,
    account: &str,
    application: &str,
    round: i32,
    now_ms: i64,
) -> Result<QueueRound, CommandError> {
    let row = tx
        .query_opt(
            &format!(
                "{SELECT_ROUNDS}
                 WHERE r.application_id = {UUID_ARG} AND r.round = $3"
            ),
            &[&application, &now_ms, &round],
        )?
        .ok_or_else(missing)?;
    round_from(&row, account, tx)
}

/// The rounds `account` may see: every round for a lead who assigns, only the assigned
/// ones for a reviewer. Undecided rounds come first, the earliest deadline at the top.
pub fn queue(tx: &Tx<'_>, account: &str, now_ms: i64) -> Result<Vec<QueueRound>, CommandError> {
    let lead = holds(tx, account, ASSIGN)?;
    if !lead {
        require(tx, account, REVIEW)?;
    }
    let rows = tx.query(
        &format!(
            "{SELECT_ROUNDS}
             WHERE ($3 OR s.reviewer = $1)
             ORDER BY d.outcome IS NOT NULL, r.review_due_at, r.application_id, r.round"
        ),
        &[&account, &now_ms, &lead],
    )?;
    rows.iter()
        .map(|row| round_from(row, account, tx))
        .collect()
}

/// A staff account that may be assigned rounds.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reviewer {
    pub id: String,
    pub name: String,
}

/// The active accounts holding the review grant, for the lead choosing an assignee.
pub fn reviewers(tx: &Tx<'_>, account: &str) -> Result<Vec<Reviewer>, CommandError> {
    require(tx, account, ASSIGN)?;
    tx.query(
        "SELECT u.id, u.name FROM identity.platform_grants g
         JOIN identity.user_refs i ON i.id = g.user_id
         JOIN accounts.users u ON u.id = i.legacy_user_id
         WHERE g.permission = $1 AND g.revoked_at IS NULL AND u.kind = 'internal'
           AND u.verified AND NOT u.disabled
         ORDER BY u.name, u.id",
        &[&REVIEW],
    )?
    .iter()
    .map(|row| {
        Ok(Reviewer {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
        })
    })
    .collect()
}

/// Assigns `reviewer` to a round that has no decision. The reviewer must hold the review
/// grant and must not belong to the organizer being reviewed. Assigning the reviewer
/// already on the round changes nothing, and a different reviewer replaces the first
/// until the round is decided.
pub fn assign(
    tx: &Tx<'_>,
    audit: &Audit,
    application: &str,
    round: i32,
    reviewer: &str,
) -> Result<QueueRound, CommandError> {
    let lead = audit.user_id.as_str();
    require(tx, lead, ASSIGN)?;
    let row = tx
        .query_opt(
            &format!(
                "SELECT a.organizer_id::text FROM organizers.applications a
                 JOIN organizers.application_rounds r ON r.application_id = a.id
                 WHERE a.id = {UUID_ARG} AND r.round = $2 FOR UPDATE OF a"
            ),
            &[&application, &round],
        )?
        .ok_or_else(missing)?;
    let organizer: String = row.try_get(0)?;
    if tx
        .query_opt(
            "SELECT 1 FROM organizers.application_decisions
             WHERE application_id = $1::text::uuid AND round = $2 AND source_ref = $3",
            &[&application, &round, &SOURCE],
        )?
        .is_some()
    {
        return Err(conflict("round"));
    }
    if !holds(tx, reviewer, REVIEW)? {
        return Err(invalid("reviewer"));
    }
    if is_member(tx, &organizer, reviewer)? {
        return Err(invalid("reviewer"));
    }
    audit.set_context(tx, "organizer_round_assign")?;
    tx.execute(
        "INSERT INTO organizers.round_assignments
             (application_id, organizer_id, round, reviewer, assigned_by, assigned_at)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, to_timestamp($6::bigint / 1000.0))
         ON CONFLICT (application_id, round) DO UPDATE
             SET reviewer = EXCLUDED.reviewer, assigned_by = EXCLUDED.assigned_by,
                 assigned_at = EXCLUDED.assigned_at
             WHERE organizers.round_assignments.reviewer <> EXCLUDED.reviewer",
        &[
            &application,
            &organizer,
            &round,
            &reviewer,
            &lead,
            &audit.at_ms,
        ],
    )?;
    tx.execute(
        "UPDATE organizers.applications SET status = 'under_review'
         WHERE id = $1::text::uuid AND status = 'submitted'",
        &[&application],
    )?;
    one(tx, lead, application, round, audit.at_ms)
}

/// Whether the account is an active member of the organizer. A reviewer must not judge
/// an application of an organizer they belong to, so this is checked again when they
/// read a proof or decide, not only when they were assigned.
fn is_member(tx: &Tx<'_>, organizer: &str, account: &str) -> Result<bool, CommandError> {
    Ok(tx
        .query_opt(
            "SELECT 1 FROM organizers.memberships m
             JOIN identity.user_refs i ON i.id = m.user_id
             WHERE m.organizer_id = $1::text::uuid AND i.legacy_user_id = $2
               AND m.revoked_at IS NULL",
            &[&organizer, &account],
        )?
        .is_some())
}

/// Records the assigned reviewer's decision for a round and moves the application to
/// the matching status. The reason is required for every outcome and is what the
/// applicant is shown. Repeating the same decision returns it again with `replayed`.
pub fn decide(
    tx: &Tx<'_>,
    audit: &Audit,
    application: &str,
    round: i32,
    outcome: Outcome,
    reason: &str,
) -> Result<Decided, CommandError> {
    let reviewer = audit.user_id.as_str();
    require(tx, reviewer, REVIEW)?;
    let app = tx
        .query_opt(
            &format!(
                "SELECT a.organizer_id::text, a.status,
                        (SELECT max(round) FROM organizers.application_rounds
                         WHERE application_id = a.id)
                 FROM organizers.applications a WHERE a.id = {UUID_ARG} FOR UPDATE OF a"
            ),
            &[&application],
        )?
        .ok_or_else(refused)?;
    let organizer: String = app.try_get(0)?;
    let status: String = app.try_get(1)?;
    let newest: Option<i32> = app.try_get(2)?;
    let assigned: Option<String> = tx
        .query_opt(
            "SELECT reviewer FROM organizers.round_assignments
             WHERE application_id = $1::text::uuid AND round = $2",
            &[&application, &round],
        )?
        .map(|row| row.try_get(0))
        .transpose()?;
    if assigned.as_deref() != Some(reviewer) {
        return Err(refused());
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > MAX_REASON_CHARS {
        return Err(invalid("reason"));
    }
    let owner_account = owner(tx, &organizer)?;
    let existing = tx.query_opt(
        "SELECT outcome, reason, decided_by FROM organizers.application_decisions
         WHERE application_id = $1::text::uuid AND round = $2 AND source_ref = $3",
        &[&application, &round, &SOURCE],
    )?;
    if let Some(existing) = existing {
        let (was, said, by): (String, String, String) = (
            existing.try_get(0)?,
            existing.try_get(1)?,
            existing.try_get(2)?,
        );
        if was != outcome.as_str() || said != reason || by != reviewer {
            return Err(conflict("decision"));
        }
        return Ok(Decided {
            round: one(tx, reviewer, application, round, audit.at_ms)?,
            owner_account,
            replayed: true,
        });
    }
    if is_member(tx, &organizer, reviewer)? {
        return Err(refused());
    }
    if newest != Some(round) || !matches!(status.as_str(), "submitted" | "under_review") {
        return Err(conflict("status"));
    }
    audit.set_context(tx, "organizer_round_decision")?;
    tx.execute(
        "INSERT INTO organizers.application_decisions
             (organizer_id, application_id, round, outcome, decided_by, decided_at, reason,
              source_ref)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, to_timestamp($6::bigint / 1000.0),
                 $7, $8)",
        &[
            &organizer,
            &application,
            &round,
            &outcome.as_str(),
            &reviewer,
            &audit.at_ms,
            &reason,
            &SOURCE,
        ],
    )?;
    tx.execute(
        "UPDATE organizers.applications SET status = $2 WHERE id = $1::text::uuid",
        &[&application, &outcome.as_str()],
    )?;
    Ok(Decided {
        round: one(tx, reviewer, application, round, audit.at_ms)?,
        owner_account,
        replayed: false,
    })
}

fn owner(tx: &Tx<'_>, organizer: &str) -> Result<Option<String>, CommandError> {
    tx.query_opt(
        "SELECT i.legacy_user_id FROM organizers.memberships m
         JOIN identity.user_refs i ON i.id = m.user_id
         WHERE m.organizer_id = $1::text::uuid AND m.role = 'owner' AND m.revoked_at IS NULL
         ORDER BY m.id LIMIT 1",
        &[&organizer],
    )?
    .map(|row| row.try_get(0))
    .transpose()
    .map_err(Into::into)
}

/// A stored proof for the reviewer assigned to a round that includes it. The read is
/// logged with the reviewer and the time, never with the bytes. Another reviewer, an
/// unassigned lead, an unknown id and a proof uploaded after the round all get the
/// same refusal.
pub fn proof(
    tx: &Tx<'_>,
    account: &str,
    application: &str,
    document: &str,
    now_ms: i64,
) -> Result<(String, String, Vec<u8>), CommandError> {
    require(tx, account, REVIEW)?;
    let row = tx
        .query_opt(
            "SELECT d.id::text, d.kind, d.media_type, d.content, s.round, s.organizer_id::text
             FROM organizers.application_documents d
             JOIN organizers.round_assignments s
               ON s.application_id = d.application_id AND s.reviewer = $3
              AND s.round >= d.submitted_round
              AND (d.superseded_at IS NULL OR NOT EXISTS (
                   SELECT 1 FROM organizers.application_documents newer
                   WHERE newer.application_id = d.application_id AND newer.kind = d.kind
                     AND newer.submitted_round IS NOT NULL AND newer.submitted_round <= s.round
                     AND newer.uploaded_at > d.uploaded_at))
             WHERE d.id = (CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text END)::uuid
               AND d.application_id = (CASE WHEN pg_input_is_valid($2::text, 'uuid')
                                            THEN $2::text END)::uuid
               AND d.submitted_round IS NOT NULL
             ORDER BY s.round DESC LIMIT 1",
            &[&document, &application, &account],
        )?
        .ok_or_else(refused)?;
    let id: String = row.try_get(0)?;
    let round: i32 = row.try_get(4)?;
    let organizer: String = row.try_get(5)?;
    if is_member(tx, &organizer, account)? {
        return Err(refused());
    }
    Audit::new(account, now_ms).set_context(tx, "organizer_proof_read")?;
    tx.execute(
        "INSERT INTO organizers.review_document_reads
             (application_id, round, document_id, read_by, read_at)
         VALUES ($1::text::uuid, $2, $3::text::uuid, $4, to_timestamp($5::bigint / 1000.0))",
        &[&application, &round, &id, &account, &now_ms],
    )?;
    Ok((row.try_get(1)?, row.try_get(2)?, row.try_get(3)?))
}

/// Raises the one overdue alert for every undecided round whose deadline has passed.
/// Returns the rounds alerted by this call, so a repeat returns none.
pub fn raise_overdue(tx: &Tx<'_>, now_ms: i64) -> Result<Vec<(String, i32)>, CommandError> {
    Audit::new("system:verification-sweep", now_ms).set_context(tx, "organizer_round_overdue")?;
    tx.query(
        "INSERT INTO organizers.round_alerts (application_id, organizer_id, round, kind, raised_at)
         SELECT r.application_id, r.organizer_id, r.round, 'overdue',
                to_timestamp($1::bigint / 1000.0)
         FROM organizers.application_rounds r
         WHERE r.review_due_at < to_timestamp($1::bigint / 1000.0)
           AND NOT EXISTS (
               SELECT 1 FROM organizers.application_decisions d
               WHERE d.application_id = r.application_id AND d.round = r.round
                 AND d.source_ref = 'console')
         ON CONFLICT DO NOTHING
         RETURNING application_id::text, round",
        &[&now_ms],
    )?
    .iter()
    .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
    .collect()
}
