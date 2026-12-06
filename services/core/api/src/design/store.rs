//! F03-02 use cases on the caller's transaction. They bind the shared design
//! model of `kemxtri-merge` to the catalog's template revisions and to the
//! append-only `wristbands.design_*` tables.
//!
//! Every function resolves the design's organizer and activity from the stored
//! row, never from the request, and grants access per action through
//! [`access`]. A revision keeps the template it was drawn with, so a later
//! catalog change cannot reach it.

use kemxtri_merge::design::{
    Access, Action, ArtworkRef, Decision, DesignError, DesignProof, DesignRevision, Features, Fit,
    ItemScope, NumberLayer, ProofBinding, QrLayer, RectMm, Sha256Digest, TemplateRevision,
    inspect_artwork,
};
use kemxtri_organizer::{
    catalog::{self, Calibration, TemplateParameters},
    tenant::TenantScope,
};
use kemxtri_postgres::{Tx, error::CommandError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::rpc::{Actor, UserKind};

/// Organizer members with this permission on the activity may prepare and
/// approve designs for it.
pub const PERMISSION: &str = "wristbands.orders.create";

/// The assumed margin between the trim edge and the printable area, until
/// production measures it (G-UJI U2).
const ASSUMED_MARGIN_MM: f64 = 1.0;
const ASSUMED_QR_CONTRAST: f64 = 4.5;
const ORGANIZER_APPROVAL: &str = "organizer_approval";
const STUDIO_REVIEW: &str = "studio_review";

#[derive(Debug)]
pub enum Failure {
    Command(CommandError),
    Design(DesignError),
    /// The caller decided on a proof that is not the stored one.
    Stale,
}

impl From<CommandError> for Failure {
    fn from(error: CommandError) -> Self {
        Self::Command(error)
    }
}

impl From<DesignError> for Failure {
    fn from(error: DesignError) -> Self {
        Self::Design(error)
    }
}

impl From<postgres::Error> for Failure {
    fn from(error: postgres::Error) -> Self {
        Self::Command(error.into())
    }
}

impl Failure {
    fn forbidden() -> Self {
        Self::Command(CommandError::forbidden())
    }
}

/// Which app the caller signed in through.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Organizer,
    Studio,
}

pub struct Caller<'a> {
    pub actor: &'a Actor,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignRow {
    pub id: Uuid,
    pub organizer_id: Uuid,
    pub activity_id: Uuid,
    pub variant_id: String,
}

impl DesignRow {
    fn scope(&self) -> ItemScope {
        ItemScope {
            organizer_id: self.organizer_id.to_string(),
            activity_id: self.activity_id.to_string(),
            item_id: self.id.to_string(),
        }
    }
}

fn is_uuid(value: &str) -> Option<Uuid> {
    Uuid::parse_str(value).ok()
}

fn design_row(tx: &Tx<'_>, id: Uuid, lock: bool) -> Result<Option<DesignRow>, Failure> {
    let sql = format!(
        "SELECT id::text, organizer_id::text, activity_id::text, variant_id
         FROM wristbands.designs WHERE id = $1::text::uuid{}",
        if lock { " FOR UPDATE" } else { "" }
    );
    tx.query_opt(&sql, &[&id.to_string()])?
        .map(|row| {
            Ok(DesignRow {
                id,
                organizer_id: parse_uuid(row.try_get(1)?)?,
                activity_id: parse_uuid(row.try_get(2)?)?,
                variant_id: row.try_get(3)?,
            })
        })
        .transpose()
}

fn parse_uuid(value: String) -> Result<Uuid, Failure> {
    Uuid::parse_str(&value).map_err(|error| Failure::Command(CommandError::storage_failure(error)))
}

/// The design, or `Forbidden` for a missing one so that a probe learns nothing
/// about designs it may not use.
fn existing(tx: &Tx<'_>, id: Uuid, lock: bool) -> Result<DesignRow, Failure> {
    design_row(tx, id, lock)?.ok_or_else(Failure::forbidden)
}

/// Resolves a grant for one action on one design from the caller's session.
fn access(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design: &DesignRow,
    action: Action,
) -> Result<Access, Failure> {
    let permitted = match (caller.role, action) {
        (Role::Organizer, Action::View | Action::Prepare | Action::Approve) => {
            TenantScope::Activity {
                organizer_id: design.organizer_id.to_string(),
                activity_id: design.activity_id.to_string(),
            }
            .require_permission(
                tx,
                &caller.actor.user_id,
                &design.organizer_id.to_string(),
                PERMISSION,
            )?;
            true
        }
        (
            Role::Studio,
            Action::View | Action::Prepare | Action::TechnicalReview | Action::OpenStudio,
        ) => caller.actor.kind == UserKind::Internal,
        _ => false,
    };
    if !permitted {
        return Err(Failure::forbidden());
    }
    Ok(Access {
        scope: design.scope(),
        actor_id: caller.actor.user_id.clone(),
        action,
    })
}

/// Creates the design that one order item will carry.
pub fn create_design(
    tx: &Tx<'_>,
    actor: &Actor,
    organizer_id: &str,
    activity_id: &str,
    variant_id: &str,
    now_ms: i64,
) -> Result<DesignRow, Failure> {
    let (Some(organizer), Some(activity)) = (is_uuid(organizer_id), is_uuid(activity_id)) else {
        return Err(Failure::forbidden());
    };
    TenantScope::Activity {
        organizer_id: organizer.to_string(),
        activity_id: activity.to_string(),
    }
    .require_permission(tx, &actor.user_id, &organizer.to_string(), PERMISSION)?;
    let exists = tx
        .query_opt(
            "SELECT 1 FROM catalog.product_variants WHERE id = $1",
            &[&variant_id],
        )?
        .is_some();
    if !exists {
        return Err(Failure::Design(DesignError::Template));
    }
    let id = Uuid::now_v7();
    tx.execute(
        "INSERT INTO wristbands.designs (id, organizer_id, activity_id, variant_id, created_by, created_at_ms)
         VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, $4, $5, $6)",
        &[
            &id.to_string(),
            &organizer.to_string(),
            &activity.to_string(),
            &variant_id,
            &actor.user_id,
            &now_ms,
        ],
    )?;
    Ok(DesignRow {
        id,
        organizer_id: organizer,
        activity_id: activity,
        variant_id: variant_id.to_owned(),
    })
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkReceipt {
    pub sha256: String,
    pub media_type: &'static str,
    pub size: usize,
}

/// Stores private artwork after the renderer's own inspection. The hash is of
/// the bytes received, and the same bytes always give the same receipt.
pub fn store_artwork(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    bytes: &[u8],
    now_ms: i64,
) -> Result<ArtworkReceipt, Failure> {
    let design = existing(tx, design_id, false)?;
    access(tx, caller, &design, Action::Prepare)?;
    let media = inspect_artwork(bytes)?;
    let digest: Sha256Digest = Sha256::digest(bytes).into();
    insert_object(
        tx,
        design.id,
        &digest,
        "artwork",
        media.content_type(),
        bytes,
        now_ms,
    )?;
    Ok(ArtworkReceipt {
        sha256: hex::encode(digest),
        media_type: media.content_type(),
        size: bytes.len(),
    })
}

fn insert_object(
    tx: &Tx<'_>,
    design_id: Uuid,
    digest: &Sha256Digest,
    kind: &str,
    media_type: &str,
    bytes: &[u8],
    now_ms: i64,
) -> Result<(), Failure> {
    tx.execute(
        "INSERT INTO wristbands.design_objects (design_id, sha256, kind, media_type, bytes, created_at_ms)
         VALUES ($1::text::uuid, $2, $3, $4, $5, $6)
         ON CONFLICT (design_id, sha256) DO NOTHING",
        &[
            &design_id.to_string(),
            &digest.as_slice(),
            &kind,
            &media_type,
            &bytes,
            &now_ms,
        ],
    )?;
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtworkInput {
    /// Hex SHA-256 from the upload receipt.
    pub sha256: String,
    pub fit: Fit,
}

/// What a client can set on a revision. Everything else comes from the stored
/// design and the catalog.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionInput {
    pub quantity: u32,
    pub artwork: Option<ArtworkInput>,
    pub number: Option<NumberLayer>,
    pub qr: Option<QrLayer>,
}

/// The template revision the catalog currently offers for a variant, with the
/// zones and contrast production has not measured yet taken from stated
/// assumptions. The revision keeps the calibration status it was drawn under.
fn current_template(
    tx: &Tx<'_>,
    variant_id: &str,
) -> Result<(TemplateRevision, i32, &'static str), Failure> {
    let catalog = catalog::load(tx, None)
        .map_err(CommandError::storage_failure)?
        .ok_or(DesignError::Template)?;
    let variant = catalog
        .variants
        .iter()
        .find(|variant| variant.id == variant_id)
        .ok_or(DesignError::Template)?;
    let calibration = match variant.parameters.calibration {
        Calibration::Assumed => "assumed",
        Calibration::Calibrated => "calibrated",
    };
    let template = template_from(variant_id, variant.template_revision, &variant.parameters)?;
    Ok((template, variant.template_revision, calibration))
}

pub fn template_from(
    variant_id: &str,
    revision: i32,
    parameters: &TemplateParameters,
) -> Result<TemplateRevision, DesignError> {
    let (Some(width_mm), Some(height_mm), Some(bleed_mm), Some(min_font_pt), Some(min_module)) = (
        parameters.slot_width_mm,
        parameters.slot_height_mm,
        parameters.bleed_mm,
        parameters.font_min_pt,
        parameters.qr_min_module_mm,
    ) else {
        // Fabric media geometry stays unknown until production names it.
        return Err(DesignError::Template);
    };
    let printable = RectMm {
        x_mm: ASSUMED_MARGIN_MM,
        y_mm: ASSUMED_MARGIN_MM,
        width_mm: width_mm - 2.0 * ASSUMED_MARGIN_MM,
        height_mm: height_mm - 2.0 * ASSUMED_MARGIN_MM,
    };
    Ok(TemplateRevision {
        template_id: variant_id.to_owned(),
        revision_id: format!("{variant_id}/r{revision}"),
        width_mm,
        height_mm,
        bleed_mm,
        safe_area: printable,
        number_zone: printable,
        qr_zone: printable,
        // Which combinations may be sold is the catalog offer's decision at
        // checkout. A proof can be drawn for any of them.
        allowed_features: [(false, false), (true, false), (false, true), (true, true)]
            .map(|(number, qr)| Features { number, qr })
            .to_vec(),
        min_font_pt,
        min_qr_module_mm: min_module,
        min_qr_contrast: ASSUMED_QR_CONTRAST,
    })
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DecisionSummary {
    pub actor_id: String,
    pub decided_at_ms: i64,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RevisionSummary {
    pub id: String,
    pub design_id: String,
    pub seq: i32,
    pub template_revision_id: String,
    /// `assumed` until production measures the template (G-UJI).
    pub template_calibration: String,
    pub quantity: u32,
    pub number: bool,
    pub qr: bool,
    pub design_sha256: String,
    pub template_sha256: String,
    pub asset_sha256: Option<String>,
    pub preview_sha256: String,
    pub pdf_sha256: String,
    pub created_by: String,
    pub created_at_ms: i64,
    pub organizer_approval: Option<DecisionSummary>,
    pub studio_review: Option<DecisionSummary>,
}

/// The seen hashes of a proof, as the client reports them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenProof {
    pub design_sha256: String,
    pub template_sha256: String,
    pub asset_sha256: Option<String>,
    pub preview_sha256: String,
    pub pdf_sha256: String,
}

struct RevisionRow {
    id: Uuid,
    design: DesignRow,
    seq: i32,
    design_document: Vec<u8>,
    template_variant_id: String,
    template_revision: i32,
    template_calibration: String,
    created_by: String,
    created_at_ms: i64,
    design_sha256: Sha256Digest,
    template_sha256: Sha256Digest,
    asset_sha256: Option<Sha256Digest>,
    preview_sha256: Sha256Digest,
    pdf_sha256: Sha256Digest,
}

fn digest(value: Vec<u8>) -> Result<Sha256Digest, Failure> {
    value.try_into().map_err(|_| {
        Failure::Command(CommandError::storage_failure(
            "stored hash has a bad length",
        ))
    })
}

fn load_revision(
    tx: &Tx<'_>,
    design: &DesignRow,
    revision_id: Uuid,
    share: bool,
) -> Result<RevisionRow, Failure> {
    let sql = format!(
        "SELECT seq, design_document, design_sha256, template_variant_id, template_revision,
                template_calibration, template_sha256, asset_sha256, preview_sha256, pdf_sha256,
                created_by, created_at_ms
         FROM wristbands.design_revisions
         WHERE id = $1::text::uuid AND design_id = $2::text::uuid{}",
        if share { " FOR SHARE" } else { "" }
    );
    let row = tx
        .query_opt(&sql, &[&revision_id.to_string(), &design.id.to_string()])?
        .ok_or_else(Failure::forbidden)?;
    Ok(RevisionRow {
        id: revision_id,
        design: design.clone(),
        seq: row.try_get(0)?,
        design_document: row.try_get(1)?,
        design_sha256: digest(row.try_get(2)?)?,
        template_variant_id: row.try_get(3)?,
        template_revision: row.try_get(4)?,
        template_calibration: row.try_get(5)?,
        template_sha256: digest(row.try_get(6)?)?,
        asset_sha256: row
            .try_get::<_, Option<Vec<u8>>>(7)?
            .map(digest)
            .transpose()?,
        preview_sha256: digest(row.try_get(8)?)?,
        pdf_sha256: digest(row.try_get(9)?)?,
        created_by: row.try_get(10)?,
        created_at_ms: row.try_get(11)?,
    })
}

impl RevisionRow {
    fn binding(&self) -> ProofBinding {
        ProofBinding {
            scope: self.design.scope(),
            design_revision_id: self.id.to_string(),
            template_revision_id: format!(
                "{}/r{}",
                self.template_variant_id, self.template_revision
            ),
            design_sha256: self.design_sha256,
            template_sha256: self.template_sha256,
            asset_sha256: self.asset_sha256,
            preview_sha256: self.preview_sha256,
            pdf_sha256: self.pdf_sha256,
        }
    }

    fn document(&self) -> Result<DesignRevision, Failure> {
        serde_json::from_slice(&self.design_document)
            .map_err(|error| Failure::Command(CommandError::storage_failure(error)))
    }
}

fn object(tx: &Tx<'_>, design_id: Uuid, sha256: &Sha256Digest) -> Result<Vec<u8>, Failure> {
    tx.query_opt(
        "SELECT bytes FROM wristbands.design_objects
         WHERE design_id = $1::text::uuid AND sha256 = $2",
        &[&design_id.to_string(), &sha256.as_slice()],
    )?
    .map(|row| row.try_get(0))
    .transpose()?
    .ok_or_else(|| Failure::Command(CommandError::storage_failure("missing design object")))
}

/// Opens the stored proof; its hashes are checked against the stored bytes.
fn restore(tx: &Tx<'_>, access: &Access, revision: &RevisionRow) -> Result<DesignProof, Failure> {
    let png = object(tx, revision.design.id, &revision.preview_sha256)?;
    let pdf = object(tx, revision.design.id, &revision.pdf_sha256)?;
    Ok(DesignProof::restore(access, revision.binding(), png, pdf)?)
}

fn decision(
    tx: &Tx<'_>,
    revision: Uuid,
    kind: &str,
) -> Result<Option<(Decision, DecisionSummary)>, Failure> {
    tx.query_opt(
        "SELECT decision, actor_id, decided_at_ms FROM wristbands.design_decisions
         WHERE revision_id = $1::text::uuid AND kind = $2",
        &[&revision.to_string(), &kind],
    )?
    .map(|row| {
        let value: serde_json::Value = row.try_get(0)?;
        let decision = serde_json::from_value(value)
            .map_err(|error| Failure::Command(CommandError::storage_failure(error)))?;
        Ok((
            decision,
            DecisionSummary {
                actor_id: row.try_get(1)?,
                decided_at_ms: row.try_get(2)?,
            },
        ))
    })
    .transpose()
}

fn summary(tx: &Tx<'_>, revision: &RevisionRow) -> Result<RevisionSummary, Failure> {
    let document = revision.document()?;
    Ok(RevisionSummary {
        id: revision.id.to_string(),
        design_id: revision.design.id.to_string(),
        seq: revision.seq,
        template_revision_id: revision.binding().template_revision_id,
        template_calibration: revision.template_calibration.clone(),
        quantity: document.quantity,
        number: document.number.is_some(),
        qr: document.qr.is_some(),
        design_sha256: hex::encode(revision.design_sha256),
        template_sha256: hex::encode(revision.template_sha256),
        asset_sha256: revision.asset_sha256.map(hex::encode),
        preview_sha256: hex::encode(revision.preview_sha256),
        pdf_sha256: hex::encode(revision.pdf_sha256),
        created_by: revision.created_by.clone(),
        created_at_ms: revision.created_at_ms,
        organizer_approval: decision(tx, revision.id, ORGANIZER_APPROVAL)?.map(|(_, s)| s),
        studio_review: decision(tx, revision.id, STUDIO_REVIEW)?.map(|(_, s)| s),
    })
}

/// Draws a new revision against the catalog's current template, stores its
/// proof and returns the revision. It starts without decisions.
pub fn create_revision(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    input: RevisionInput,
    now_ms: i64,
) -> Result<RevisionSummary, Failure> {
    // Serialize concurrent revisions of one design so `seq` stays gapless.
    let design = existing(tx, design_id, true)?;
    let access = access(tx, caller, &design, Action::Prepare)?;
    let (template, template_revision, calibration) = current_template(tx, &design.variant_id)?;
    let artwork = match input.artwork {
        Some(artwork) => {
            let sha256: Sha256Digest = hex::decode(&artwork.sha256)
                .ok()
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or(DesignError::Artwork)?;
            let bytes = tx
                .query_opt(
                    "SELECT bytes FROM wristbands.design_objects
                     WHERE design_id = $1::text::uuid AND sha256 = $2 AND kind = 'artwork'",
                    &[&design.id.to_string(), &sha256.as_slice()],
                )?
                .map(|row| row.try_get::<_, Vec<u8>>(0))
                .transpose()?
                .ok_or(DesignError::Artwork)?;
            Some((
                ArtworkRef {
                    asset_id: artwork.sha256,
                    sha256,
                    fit: artwork.fit,
                },
                bytes,
            ))
        }
        None => None,
    };
    let seq: i32 = tx
        .query_one(
            "SELECT COALESCE(max(seq), 0) + 1 FROM wristbands.design_revisions
             WHERE design_id = $1::text::uuid",
            &[&design.id.to_string()],
        )?
        .try_get(0)?;
    let id = Uuid::now_v7();
    let (artwork_ref, artwork_bytes) = artwork.unzip();
    let document = DesignRevision {
        version: 1,
        scope: design.scope(),
        revision_id: id.to_string(),
        template_revision_id: template.revision_id.clone(),
        quantity: input.quantity,
        artwork: artwork_ref,
        number: input.number,
        qr: input.qr,
    };
    let proof = document.render_proof(&access, &template, artwork_bytes)?;
    let stored = proof.artifacts_for_storage(&access)?;
    let binding = stored.binding;
    if binding.design_revision_id != id.to_string() {
        return Err(Failure::Design(DesignError::Revision));
    }
    insert_object(
        tx,
        design.id,
        &binding.preview_sha256,
        "preview",
        "image/png",
        stored.png,
        now_ms,
    )?;
    insert_object(
        tx,
        design.id,
        &binding.pdf_sha256,
        "sample_pdf",
        "application/pdf",
        stored.pdf,
        now_ms,
    )?;
    tx.execute(
        "INSERT INTO wristbands.design_revisions
            (id, design_id, seq, design_document, design_sha256, template_document, template_sha256,
             template_variant_id, template_revision, template_calibration,
             asset_sha256, preview_sha256, pdf_sha256, created_by, created_at_ms)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        &[
            &id.to_string(),
            &design.id.to_string(),
            &seq,
            &stored.design_json,
            &binding.design_sha256.as_slice(),
            &stored.template_json,
            &binding.template_sha256.as_slice(),
            &design.variant_id,
            &template_revision,
            &calibration,
            &binding.asset_sha256.as_ref().map(|digest| digest.as_slice()),
            &binding.preview_sha256.as_slice(),
            &binding.pdf_sha256.as_slice(),
            &caller.actor.user_id,
            &now_ms,
        ],
    )?;
    let revision = load_revision(tx, &design, id, false)?;
    summary(tx, &revision)
}

pub fn list_revisions(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
) -> Result<Vec<RevisionSummary>, Failure> {
    let design = existing(tx, design_id, false)?;
    access(tx, caller, &design, Action::View)?;
    let ids = tx.query(
        "SELECT id::text FROM wristbands.design_revisions
         WHERE design_id = $1::text::uuid ORDER BY seq",
        &[&design.id.to_string()],
    )?;
    ids.iter()
        .map(|row| {
            let id = parse_uuid(row.try_get(0)?)?;
            summary(tx, &load_revision(tx, &design, id, false)?)
        })
        .collect()
}

/// The PNG the revision's approval binds to.
pub fn preview_png(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
) -> Result<Vec<u8>, Failure> {
    let design = existing(tx, design_id, false)?;
    let access = access(tx, caller, &design, Action::View)?;
    let revision = load_revision(tx, &design, revision_id, false)?;
    let proof = restore(tx, &access, &revision)?;
    Ok(proof.preview(&access)?.1.to_vec())
}

fn seen_binding(revision: &RevisionRow, seen: &SeenProof) -> Result<ProofBinding, Failure> {
    let parse = |value: &str| -> Result<Sha256Digest, Failure> {
        hex::decode(value)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(Failure::Stale)
    };
    let mut binding = revision.binding();
    binding.design_sha256 = parse(&seen.design_sha256)?;
    binding.template_sha256 = parse(&seen.template_sha256)?;
    binding.asset_sha256 = seen.asset_sha256.as_deref().map(parse).transpose()?;
    binding.preview_sha256 = parse(&seen.preview_sha256)?;
    binding.pdf_sha256 = parse(&seen.pdf_sha256)?;
    Ok(binding)
}

fn record_decision(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
    seen: &SeenProof,
    action: Action,
    now_ms: i64,
) -> Result<RevisionSummary, Failure> {
    let kind = if action == Action::Approve {
        ORGANIZER_APPROVAL
    } else {
        STUDIO_REVIEW
    };
    let design = existing(tx, design_id, false)?;
    let access = access(tx, caller, &design, action)?;
    let revision = load_revision(tx, &design, revision_id, true)?;
    let proof = restore(tx, &access, &revision)?;
    let seen = seen_binding(&revision, seen)?;
    let decided = proof
        .decide(&access, &seen, now_ms)
        .map_err(|error| match error {
            DesignError::Revision => Failure::Stale,
            error => Failure::Design(error),
        })?;
    let inserted = tx.execute(
        "INSERT INTO wristbands.design_decisions (id, revision_id, kind, actor_id, decided_at_ms, decision)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, $6)
         ON CONFLICT (revision_id, kind) DO NOTHING",
        &[
            &Uuid::now_v7().to_string(),
            &revision.id.to_string(),
            &kind,
            &caller.actor.user_id,
            &now_ms,
            &serde_json::to_value(&decided).map_err(CommandError::storage_failure)?,
        ],
    )?;
    if inserted == 1 {
        let permission = if kind == ORGANIZER_APPROVAL {
            "wristbands.designs.approve"
        } else {
            "wristbands.designs.review"
        };
        tx.execute(
            "INSERT INTO audit.audit_logs (actor_id, action, target_type, target_ref, reason, outcome)
             VALUES ($1, $2, 'design_revision',
                     jsonb_build_object('design_id', $3::text, 'revision_id', $4::text),
                     'design_decision', 'succeeded')",
            &[
                &caller.actor.user_id,
                &permission,
                &design.id.to_string(),
                &revision.id.to_string(),
            ],
        )?;
    }
    summary(tx, &revision)
}

/// The organizer approves the exact proof they saw. Repeating it keeps the
/// first decision.
pub fn approve(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
    seen: &SeenProof,
    now_ms: i64,
) -> Result<RevisionSummary, Failure> {
    record_decision(
        tx,
        caller,
        design_id,
        revision_id,
        seen,
        Action::Approve,
        now_ms,
    )
}

/// Studio's technical decision on the exact proof its reviewer inspected.
pub fn technical_review(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
    seen: &SeenProof,
    now_ms: i64,
) -> Result<RevisionSummary, Failure> {
    record_decision(
        tx,
        caller,
        design_id,
        revision_id,
        seen,
        Action::TechnicalReview,
        now_ms,
    )
}

/// The sample PDF for a technical reviewer, before any decision.
pub fn review_sample_pdf(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
) -> Result<Vec<u8>, Failure> {
    let design = existing(tx, design_id, false)?;
    let access = access(tx, caller, &design, Action::TechnicalReview)?;
    let revision = load_revision(tx, &design, revision_id, false)?;
    let proof = restore(tx, &access, &revision)?;
    Ok(proof.review_sample_pdf(&access)?.1.to_vec())
}

/// Studio opens a revision only when both decisions are on file for it. The
/// revision is chosen by id, so it does not move when the catalog or a newer
/// revision appears.
pub fn open_in_studio(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
    revision_id: Uuid,
) -> Result<Vec<u8>, Failure> {
    let design = existing(tx, design_id, false)?;
    let access = access(tx, caller, &design, Action::OpenStudio)?;
    let revision = load_revision(tx, &design, revision_id, true)?;
    let proof = restore(tx, &access, &revision)?;
    let approval = decision(tx, revision.id, ORGANIZER_APPROVAL)?
        .map(|(decision, _)| decision)
        .ok_or(DesignError::ApprovalRequired)?;
    let review = decision(tx, revision.id, STUDIO_REVIEW)?
        .map(|(decision, _)| decision)
        .ok_or(DesignError::ReviewRequired)?;
    Ok(proof
        .studio_sample_pdf(&access, &revision.binding(), &approval, &review)?
        .to_vec())
}

/// The approval checkout freezes onto an order item.
pub struct FrozenApproval {
    pub binding: ProofBinding,
    pub decision: Decision,
}

/// The newest revision the organizer has approved, locked so that checkout can
/// copy it into the item's snapshot in the same transaction.
pub fn approved_for_checkout(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
) -> Result<Option<FrozenApproval>, Failure> {
    let design = existing(tx, design_id, false)?;
    let access = access(tx, caller, &design, Action::Approve)?;
    let Some(row) = tx.query_opt(
        "SELECT r.id::text FROM wristbands.design_revisions r
         JOIN wristbands.design_decisions d ON d.revision_id = r.id AND d.kind = $2
         WHERE r.design_id = $1::text::uuid ORDER BY r.seq DESC LIMIT 1
         FOR SHARE OF r, d",
        &[&design.id.to_string(), &ORGANIZER_APPROVAL],
    )?
    else {
        return Ok(None);
    };
    let revision = load_revision(tx, &design, parse_uuid(row.try_get(0)?)?, false)?;
    let proof = restore(tx, &access, &revision)?;
    let (approval, _) =
        decision(tx, revision.id, ORGANIZER_APPROVAL)?.ok_or(DesignError::ApprovalRequired)?;
    let binding = proof.checkout_binding(&access, &approval)?.clone();
    Ok(Some(FrozenApproval {
        binding,
        decision: approval,
    }))
}

/// The newest revision with both decisions: what Studio prints when no
/// revision was frozen on the item.
pub fn latest_ready_for_studio(
    tx: &Tx<'_>,
    caller: &Caller<'_>,
    design_id: Uuid,
) -> Result<Option<RevisionSummary>, Failure> {
    let design = existing(tx, design_id, false)?;
    access(tx, caller, &design, Action::OpenStudio)?;
    let Some(row) = tx.query_opt(
        "SELECT r.id::text FROM wristbands.design_revisions r
         JOIN wristbands.design_decisions a ON a.revision_id = r.id AND a.kind = $2
         JOIN wristbands.design_decisions s ON s.revision_id = r.id AND s.kind = $3
         WHERE r.design_id = $1::text::uuid ORDER BY r.seq DESC LIMIT 1
         FOR SHARE OF r, a, s",
        &[&design.id.to_string(), &ORGANIZER_APPROVAL, &STUDIO_REVIEW],
    )?
    else {
        return Ok(None);
    };
    let revision = load_revision(tx, &design, parse_uuid(row.try_get(0)?)?, false)?;
    Ok(Some(summary(tx, &revision)?))
}
