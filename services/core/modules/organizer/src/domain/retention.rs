//! Pilot retention policy for operational onboarding and profile data.

// The pilot uses fixed-offset WIB. A calendar day preserves the local clock time.
const DAY_MS: i64 = 86_400_000;

/// Opaque identifiers of the specific data subject to deletion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject<'a> {
    VerificationCopies {
        organizer_id: &'a str,
        application_id: &'a str,
    },
    BuyerProfile {
        user_id: &'a str,
    },
    PayoutAccount {
        organizer_id: &'a str,
        account_id: &'a str,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transactions {
    /// At least one related commitment is open, or settlement is unconfirmed.
    Pending,
    /// All commitments are settled. `None` means there were no related transactions.
    Settled { last_at_ms: Option<i64> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetainedData<'a> {
    VerificationCopies {
        organizer_id: &'a str,
        application_id: &'a str,
        /// Set by the application workflow once the process is final, including any appeal.
        finalized_at_ms: Option<i64>,
    },
    BuyerProfile {
        user_id: &'a str,
        closed_at_ms: Option<i64>,
        transactions: Transactions,
    },
    PayoutAccount {
        organizer_id: &'a str,
        account_id: &'a str,
        deactivated_at_ms: Option<i64>,
        transactions: Transactions,
    },
}

impl<'a> RetainedData<'a> {
    pub fn subject(self) -> Subject<'a> {
        match self {
            Self::VerificationCopies {
                organizer_id,
                application_id,
                ..
            } => Subject::VerificationCopies {
                organizer_id,
                application_id,
            },
            Self::BuyerProfile { user_id, .. } => Subject::BuyerProfile { user_id },
            Self::PayoutAccount {
                organizer_id,
                account_id,
                ..
            } => Subject::PayoutAccount {
                organizer_id,
                account_id,
            },
        }
    }

    fn trigger(self) -> (Option<i64>, i64) {
        let (ended_at_ms, transactions) = match self {
            Self::VerificationCopies {
                finalized_at_ms, ..
            } => return (finalized_at_ms, 90),
            Self::BuyerProfile {
                closed_at_ms,
                transactions,
                ..
            } => (closed_at_ms, transactions),
            Self::PayoutAccount {
                deactivated_at_ms,
                transactions,
                ..
            } => (deactivated_at_ms, transactions),
        };
        let started_at_ms = match transactions {
            Transactions::Pending => None,
            Transactions::Settled { last_at_ms } => {
                ended_at_ms.map(|ended| ended.max(last_at_ms.unwrap_or(ended)))
            }
        };
        (started_at_ms, 30)
    }
}

/// Durable deletion metadata, recorded after erasure and retained for recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deletion<'a> {
    pub subject: Subject<'a>,
    pub deleted_at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    AwaitingTrigger,
    InvalidDeadline,
    KeepUntil {
        due_at_ms: i64,
    },
    Delete {
        due_at_ms: i64,
    },
    /// Ensure the operational data stays erased and reuse the existing audit record.
    EnforceDeletion {
        deleted_at_ms: i64,
    },
}

/// Evaluate authoritative facts. During recovery, load the latest deletion
/// decisions and committed business transactions before evaluating.
pub fn decide(data: RetainedData<'_>, deletion: Option<Deletion<'_>>, now_ms: i64) -> Decision {
    let subject = data.subject();
    if let Some(deletion) = deletion.filter(|deletion| deletion.subject == subject) {
        return Decision::EnforceDeletion {
            deleted_at_ms: deletion.deleted_at_ms,
        };
    }

    let (started_at_ms, days) = data.trigger();
    let Some(started_at_ms) = started_at_ms else {
        return Decision::AwaitingTrigger;
    };
    let Some(due_at_ms) = started_at_ms.checked_add(days * DAY_MS) else {
        return Decision::InvalidDeadline;
    };
    if now_ms < due_at_ms {
        return Decision::KeepUntil { due_at_ms };
    }
    Decision::Delete { due_at_ms }
}

/// Mask a bank account number or NPWP in a summary. Short or unrecognized
/// values are fully masked, including legacy values in unfamiliar formats.
pub fn mask_financial_number(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let mut masked = String::from("••••");
    if value
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b' ' | b'.' | b'-'))
    {
        let mut digits = value.bytes().rev().filter(u8::is_ascii_digit);
        let suffix: Vec<u8> = digits.by_ref().take(4).collect();
        if digits.next().is_some() {
            masked.extend(suffix.into_iter().rev().map(char::from));
        }
    }
    Some(masked)
}

#[cfg(test)]
mod tests;
