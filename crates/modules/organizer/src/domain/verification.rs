use kemxtri_kernel::uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerificationRole {
    Owner,
    RoundReviewer,
    AppealReviewer,
}

/// Scope established by Core from membership or the review assignment.
#[derive(Clone, Copy)]
pub struct VerificationActor {
    pub application_id: Uuid,
    pub user_id: Uuid,
    pub role: VerificationRole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundOutcome {
    Approved,
    RevisionRequired,
    Rejected,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RoundDecision {
    pub round_id: Uuid,
    pub outcome: RoundOutcome,
    pub reviewer_id: Uuid,
    pub decided_at_ms: i64,
    pub reason: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppealOutcome {
    Approved,
    RejectionUpheld,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AppealDecision {
    pub outcome: AppealOutcome,
    pub reviewer_id: Uuid,
    pub decided_at_ms: i64,
    pub reason: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Appeal {
    pub rejected_round_id: Uuid,
    pub submitted_by: Uuid,
    pub received_at_ms: i64,
    pub review_due_at_ms: i64,
    pub reason: String,
    pub evidence_ids: Vec<Uuid>,
    pub decision: Option<AppealDecision>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DecisionHistory<'a> {
    pub rounds: &'a [RoundDecision],
    pub appeal: Option<&'a Appeal>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum VerificationError {
    #[error("actor is outside the application or action scope")]
    Forbidden,
    #[error("this review round cannot be decided")]
    RoundUnavailable,
    #[error("the application has no rejected round eligible for appeal")]
    AppealIneligible,
    #[error("an appeal reason or evidence is required")]
    IncompleteAppeal,
    #[error("the appeal evidence could not be verified for this application")]
    InvalidAppealEvidence,
    #[error("the verification calendar did not provide a valid deadline")]
    InvalidDeadline,
    #[error("the application has no appeal")]
    NoAppeal,
    #[error("the original rejecting reviewer cannot decide the appeal")]
    OriginalReviewer,
    #[error("the appeal decision predates the appeal receipt")]
    DecisionBeforeAppeal,
    #[error("a decision reason is required")]
    MissingDecisionReason,
    #[error("a decision already exists with different details")]
    DecisionConflict,
}

/// Decision history for one verification application. Core supplies the active
/// review round and serializes writes for the application in its transaction.
pub struct VerificationHistory {
    application_id: Uuid,
    rounds: Vec<RoundDecision>,
    appeal: Option<Appeal>,
}

impl VerificationHistory {
    pub fn new(application_id: Uuid) -> Self {
        Self {
            application_id,
            rounds: Vec::new(),
            appeal: None,
        }
    }

    pub fn history(
        &self,
        actor: VerificationActor,
    ) -> Result<DecisionHistory<'_>, VerificationError> {
        if actor.application_id != self.application_id {
            return Err(VerificationError::Forbidden);
        }
        let appeal = match actor.role {
            VerificationRole::Owner | VerificationRole::AppealReviewer => self.appeal.as_ref(),
            VerificationRole::RoundReviewer => None,
        };
        Ok(DecisionHistory {
            rounds: &self.rounds,
            appeal,
        })
    }

    pub fn record_round_decision(
        &mut self,
        actor: VerificationActor,
        round_id: Uuid,
        outcome: RoundOutcome,
        reason: &str,
        decided_at_ms: i64,
    ) -> Result<DecisionHistory<'_>, VerificationError> {
        self.require_role(actor, VerificationRole::RoundReviewer)?;
        let reason = decision_reason(reason)?;
        if let Some(decision) = self
            .rounds
            .iter()
            .find(|decision| decision.round_id == round_id)
        {
            if decision.reviewer_id != actor.user_id
                || decision.outcome != outcome
                || decision.reason != reason
            {
                return Err(VerificationError::DecisionConflict);
            }
            return self.history(actor);
        }
        if let Some(previous) = self.rounds.last()
            && (previous.outcome != RoundOutcome::RevisionRequired
                || decided_at_ms < previous.decided_at_ms)
        {
            return Err(VerificationError::RoundUnavailable);
        }

        self.rounds.push(RoundDecision {
            round_id,
            outcome,
            reviewer_id: actor.user_id,
            decided_at_ms,
            reason: reason.to_owned(),
        });
        self.history(actor)
    }

    /// Core must verify that every submitted reference identifies existing evidence
    /// that the actor may use on this application. The resolver returns `None` if
    /// any reference fails verification. The calendar callback uses the same
    /// three-business-day WIB rule as the review rounds. Replays use the saved appeal.
    pub fn submit_appeal(
        &mut self,
        actor: VerificationActor,
        reason: &str,
        resolve_evidence: impl FnOnce(VerificationActor) -> Option<Vec<Uuid>>,
        received_at_ms: i64,
        review_due_at: impl FnOnce(i64) -> Option<i64>,
    ) -> Result<DecisionHistory<'_>, VerificationError> {
        self.require_role(actor, VerificationRole::Owner)?;
        if self.appeal.is_some() {
            return self.history(actor);
        }
        let rejection = self
            .rounds
            .last()
            .filter(|decision| {
                decision.outcome == RoundOutcome::Rejected
                    && received_at_ms >= decision.decided_at_ms
            })
            .ok_or(VerificationError::AppealIneligible)?;
        let reason = reason.trim();
        let evidence_ids =
            resolve_evidence(actor).ok_or(VerificationError::InvalidAppealEvidence)?;
        if reason.is_empty() && evidence_ids.is_empty() {
            return Err(VerificationError::IncompleteAppeal);
        }
        let review_due_at_ms = review_due_at(received_at_ms)
            .filter(|&due_at_ms| due_at_ms > received_at_ms)
            .ok_or(VerificationError::InvalidDeadline)?;

        self.appeal = Some(Appeal {
            rejected_round_id: rejection.round_id,
            submitted_by: actor.user_id,
            received_at_ms,
            review_due_at_ms,
            reason: reason.to_owned(),
            evidence_ids,
            decision: None,
        });
        self.history(actor)
    }

    pub fn decide_appeal(
        &mut self,
        actor: VerificationActor,
        outcome: AppealOutcome,
        reason: &str,
        decided_at_ms: i64,
    ) -> Result<DecisionHistory<'_>, VerificationError> {
        self.require_role(actor, VerificationRole::AppealReviewer)?;
        let appeal = self.appeal.as_mut().ok_or(VerificationError::NoAppeal)?;
        if self
            .rounds
            .last()
            .is_some_and(|rejection| rejection.reviewer_id == actor.user_id)
        {
            return Err(VerificationError::OriginalReviewer);
        }
        let reason = decision_reason(reason)?;
        if let Some(decision) = &appeal.decision {
            if decision.reviewer_id != actor.user_id
                || decision.outcome != outcome
                || decision.reason != reason
            {
                return Err(VerificationError::DecisionConflict);
            }
            return self.history(actor);
        }
        if decided_at_ms < appeal.received_at_ms {
            return Err(VerificationError::DecisionBeforeAppeal);
        }
        appeal.decision = Some(AppealDecision {
            outcome,
            reviewer_id: actor.user_id,
            decided_at_ms,
            reason: reason.to_owned(),
        });
        self.history(actor)
    }

    fn require_role(
        &self,
        actor: VerificationActor,
        role: VerificationRole,
    ) -> Result<(), VerificationError> {
        if actor.application_id != self.application_id || actor.role != role {
            return Err(VerificationError::Forbidden);
        }
        Ok(())
    }
}

fn decision_reason(reason: &str) -> Result<&str, VerificationError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(VerificationError::MissingDecisionReason);
    }
    Ok(reason)
}
