//! Decisions for recording actual Activity times. Core must load the Activity
//! and verify grants on the server, then apply decisions in a single transaction.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivityScope<'a> {
    pub organizer_id: &'a str,
    pub activity_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityStatus {
    Draft,
    Published,
    Completed,
    Archived,
    Cancelled,
}

impl ActivityStatus {
    /// A necessary condition for ticket sales. Publication and checkout still
    /// enforce their eligibility rules.
    pub fn permits_ticket_sales(self) -> bool {
        self == Self::Published
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActualAction {
    Start,
    Complete,
}

/// Derived from the authenticated officer's active assignment and permission.
pub struct AssignedOfficer<'a> {
    pub scope: ActivityScope<'a>,
    pub actor_id: &'a str,
    pub action: ActualAction,
}

/// Derived from a platform review permission scoped to this Activity.
pub struct DisputeReviewer<'a> {
    pub scope: ActivityScope<'a>,
    pub actor_id: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActualRecord {
    pub actor_id: String,
    pub at_unix_ms: i64,
}

pub struct ActualActivity<'a> {
    pub scope: ActivityScope<'a>,
    pub status: ActivityStatus,
    pub started: Option<ActualRecord>,
    pub completed: Option<ActualRecord>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Confirmation<'a> {
    Existing(&'a ActualRecord),
    RecordStart(ActualRecord),
    /// Save the record and change the Activity status to Completed together.
    RecordCompletion(ActualRecord),
}

#[derive(Debug, PartialEq, Eq)]
pub struct StartReview<'a> {
    pub scope: ActivityScope<'a>,
    pub original_start_unix_ms: i64,
    pub review: ActualRecord,
    pub finding: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ActualError {
    Forbidden,
    InvalidStatus,
    MissingStart,
    InvalidTime,
    InvalidFinding,
}

impl<'a> ActualActivity<'a> {
    /// Call with times from Core's clock and a fresh, locked Activity snapshot.
    pub fn confirm(
        &self,
        officer: &AssignedOfficer<'_>,
        action: ActualAction,
        now_unix_ms: i64,
    ) -> Result<Confirmation<'_>, ActualError> {
        if officer.scope != self.scope || officer.action != action {
            return Err(ActualError::Forbidden);
        }

        let existing = match action {
            ActualAction::Start => self.started.as_ref(),
            ActualAction::Complete => self.completed.as_ref(),
        };
        if let Some(record) = existing {
            return Ok(Confirmation::Existing(record));
        }
        if self.status != ActivityStatus::Published {
            return Err(ActualError::InvalidStatus);
        }

        let record = ActualRecord {
            actor_id: officer.actor_id.into(),
            at_unix_ms: now_unix_ms,
        };
        match action {
            ActualAction::Start => Ok(Confirmation::RecordStart(record)),
            ActualAction::Complete => {
                let started = self.started.as_ref().ok_or(ActualError::MissingStart)?;
                if now_unix_ms < started.at_unix_ms {
                    return Err(ActualError::InvalidTime);
                }
                Ok(Confirmation::RecordCompletion(record))
            }
        }
    }

    pub fn reviewable_start(
        &self,
        reviewer: &DisputeReviewer<'_>,
    ) -> Result<&ActualRecord, ActualError> {
        if reviewer.scope != self.scope {
            return Err(ActualError::Forbidden);
        }
        self.started.as_ref().ok_or(ActualError::MissingStart)
    }

    /// Append the result to the chronology and retain the original start.
    pub fn review_start(
        &self,
        reviewer: &DisputeReviewer<'_>,
        finding: &str,
        now_unix_ms: i64,
    ) -> Result<StartReview<'a>, ActualError> {
        let started = self.reviewable_start(reviewer)?;
        if now_unix_ms < started.at_unix_ms {
            return Err(ActualError::InvalidTime);
        }
        let finding = finding.trim();
        if finding.is_empty() || finding.len() > 2_048 {
            return Err(ActualError::InvalidFinding);
        }
        Ok(StartReview {
            scope: self.scope,
            original_start_unix_ms: started.at_unix_ms,
            review: ActualRecord {
                actor_id: reviewer.actor_id.into(),
                at_unix_ms: now_unix_ms,
            },
            finding: finding.into(),
        })
    }
}

#[cfg(test)]
#[path = "activity_actual_tests.rs"]
mod tests;
