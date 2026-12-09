use serde::{Deserialize, Serialize};

use super::{DesignError, Sha256Digest, digest};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemScope {
    pub organizer_id: String,
    pub activity_id: String,
    pub item_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    View,
    Prepare,
    Approve,
    TechnicalReview,
    OpenStudio,
}

/// A grant resolved by the caller from authentication and item authorization.
/// Never deserialize one from a client request.
pub struct Access {
    pub scope: ItemScope,
    pub actor_id: String,
    pub action: Action,
}

impl Access {
    pub(super) fn require(&self, scope: &ItemScope, action: Action) -> Result<(), DesignError> {
        self.require_scope(scope)?;
        if self.action != action {
            return Err(DesignError::Forbidden);
        }
        Ok(())
    }

    pub(super) fn require_scope(&self, scope: &ItemScope) -> Result<(), DesignError> {
        if &self.scope != scope
            || [
                &self.actor_id,
                &scope.organizer_id,
                &scope.activity_id,
                &scope.item_id,
            ]
            .into_iter()
            .any(|id| id.is_empty())
        {
            return Err(DesignError::Forbidden);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProofBinding {
    pub scope: ItemScope,
    pub design_revision_id: String,
    pub template_revision_id: String,
    pub design_sha256: Sha256Digest,
    pub template_sha256: Sha256Digest,
    pub asset_sha256: Option<Sha256Digest>,
    pub preview_sha256: Sha256Digest,
    pub pdf_sha256: Sha256Digest,
}

/// Persist decisions append-only. Load them from the authoritative store,
/// along with the binding frozen at checkout or selected for production.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    binding: ProofBinding,
    action: Action,
    actor_id: String,
    decided_at_ms: i64,
}

pub struct DesignProof {
    binding: ProofBinding,
    png: Vec<u8>,
    pdf: Vec<u8>,
    /// The exact JSON of the design and template that `binding` hashed. Only a
    /// freshly rendered proof carries them; a restored one cannot be stored again.
    documents: Option<(Vec<u8>, Vec<u8>)>,
}

pub struct ProofArtifacts<'a> {
    pub binding: &'a ProofBinding,
    pub png: &'a [u8],
    pub pdf: &'a [u8],
    pub design_json: &'a [u8],
    pub template_json: &'a [u8],
}

impl DesignProof {
    pub(super) fn new(
        binding: ProofBinding,
        png: Vec<u8>,
        pdf: Vec<u8>,
        design_json: Vec<u8>,
        template_json: Vec<u8>,
    ) -> Self {
        Self {
            binding,
            png,
            pdf,
            documents: Some((design_json, template_json)),
        }
    }

    /// Opens the original proof bytes from private storage. The binding must
    /// come from the same authoritative revision or order item record.
    pub fn restore(
        access: &Access,
        binding: ProofBinding,
        png: Vec<u8>,
        pdf: Vec<u8>,
    ) -> Result<Self, DesignError> {
        access.require_scope(&binding.scope)?;
        if digest(&png) != binding.preview_sha256 || digest(&pdf) != binding.pdf_sha256 {
            return Err(DesignError::Revision);
        }
        Ok(Self {
            binding,
            png,
            pdf,
            documents: None,
        })
    }

    pub fn preview(&self, access: &Access) -> Result<(&ProofBinding, &[u8]), DesignError> {
        access.require_scope(&self.binding.scope)?;
        Ok((&self.binding, &self.png))
    }

    /// Core persists the rendered pair to private storage before serving previews.
    pub fn artifacts_for_storage(
        &self,
        access: &Access,
    ) -> Result<ProofArtifacts<'_>, DesignError> {
        access.require(&self.binding.scope, Action::Prepare)?;
        let (design_json, template_json) = self.documents.as_ref().ok_or(DesignError::Revision)?;
        Ok(ProofArtifacts {
            binding: &self.binding,
            png: &self.png,
            pdf: &self.pdf,
            design_json,
            template_json,
        })
    }

    /// A Studio reviewer can inspect the sample before recording a decision.
    pub fn review_sample_pdf(
        &self,
        access: &Access,
    ) -> Result<(&ProofBinding, &[u8]), DesignError> {
        access.require(&self.binding.scope, Action::TechnicalReview)?;
        Ok((&self.binding, &self.pdf))
    }

    /// Record a positive decision for the exact proof seen by the actor.
    /// The caller supplies server time.
    pub fn decide(
        &self,
        access: &Access,
        seen: &ProofBinding,
        decided_at_ms: i64,
    ) -> Result<Decision, DesignError> {
        access.require_scope(&self.binding.scope)?;
        if !matches!(access.action, Action::Approve | Action::TechnicalReview) {
            return Err(DesignError::Forbidden);
        }
        if seen != &self.binding || decided_at_ms <= 0 {
            return Err(DesignError::Revision);
        }
        Ok(Decision {
            binding: self.binding.clone(),
            action: access.action,
            actor_id: access.actor_id.clone(),
            decided_at_ms,
        })
    }

    /// Returns the binding to freeze on the order item in checkout's transaction.
    pub fn checkout_binding(
        &self,
        access: &Access,
        approval: &Decision,
    ) -> Result<&ProofBinding, DesignError> {
        access.require(&self.binding.scope, Action::Approve)?;
        self.require_decision(approval, Action::Approve)?;
        Ok(&self.binding)
    }

    /// Opens the approved sample PDF in Studio. Production rows are supplied
    /// separately by the production manifest.
    pub fn studio_sample_pdf(
        &self,
        access: &Access,
        selected: &ProofBinding,
        approval: &Decision,
        review: &Decision,
    ) -> Result<&[u8], DesignError> {
        access.require(&self.binding.scope, Action::OpenStudio)?;
        if selected != &self.binding {
            return Err(DesignError::Revision);
        }
        self.require_decision(approval, Action::Approve)?;
        self.require_decision(review, Action::TechnicalReview)?;
        Ok(&self.pdf)
    }

    fn require_decision(&self, decision: &Decision, action: Action) -> Result<(), DesignError> {
        if decision.binding != self.binding
            || decision.action != action
            || decision.actor_id.is_empty()
            || decision.decided_at_ms <= 0
        {
            return Err(match action {
                Action::Approve => DesignError::ApprovalRequired,
                _ => DesignError::ReviewRequired,
            });
        }
        Ok(())
    }
}
