//! F02-02: the Personal and Organization application form.
//!
//! An application (F02-01) holds the applicant's answers, the private proofs and one
//! row per complete submission. Every function resolves the application from storage
//! and checks the caller's membership and grant in the same transaction. A draft may
//! be incomplete and stays private to the owner. A complete submission records when
//! it arrived and when the review round is due. Summaries carry a masked tail of the
//! tax and account numbers, never the full values.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use serde::{Deserialize, Serialize};

use crate::onboarding::{Access, Application, Kind, application};
use crate::tenant::TenantScope;

/// Statuses in which the owner may still change the application.
fn editable(status: &str) -> bool {
    matches!(status, "draft" | "revision_required")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentKind {
    Identity,
    Bank,
    Tax,
    Nib,
}

impl DocumentKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "identity" => Some(Self::Identity),
            "bank" => Some(Self::Bank),
            "tax" => Some(Self::Tax),
            "nib" => Some(Self::Nib),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Identity => "identity",
            Self::Bank => "bank",
            Self::Tax => "tax",
            Self::Nib => "nib",
        }
    }
}

/// The proofs a complete application carries: Personal sends identity, an account
/// proof in the applicant's own name and a personal NPWP. Organization adds the NIB.
pub const fn required_documents(kind: Kind) -> &'static [DocumentKind] {
    match kind {
        Kind::Personal => &[
            DocumentKind::Identity,
            DocumentKind::Bank,
            DocumentKind::Tax,
        ],
        Kind::Organization => &[
            DocumentKind::Nib,
            DocumentKind::Identity,
            DocumentKind::Bank,
            DocumentKind::Tax,
        ],
    }
}

/// The applicant's answers. Every key is optional while the form is a draft.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Fields {
    pub name: String,
    pub email: String,
    pub address: String,
    pub city: String,
    pub postal_code: String,
    pub contact_phone: String,
    pub company_phone: String,
    pub nib: String,
    pub responsible_name: String,
    pub identity_type: String,
    pub identity_number: String,
    pub tax_id: String,
    pub bank_name: String,
    pub account_number: String,
}

/// JSON name, maximum length, whether a complete application needs it, and the kind
/// that may use it (`None` for both).
const FIELDS: [(&str, usize, bool, Option<Kind>); 14] = [
    ("name", 80, true, None),
    ("email", 254, true, None),
    ("address", 240, true, None),
    ("city", 60, false, None),
    ("postalCode", 5, false, None),
    ("contactPhone", 30, false, None),
    ("companyPhone", 30, true, Some(Kind::Organization)),
    ("nib", 30, true, Some(Kind::Organization)),
    ("responsibleName", 60, true, Some(Kind::Organization)),
    ("identityType", 40, true, None),
    ("identityNumber", 40, true, None),
    ("taxId", 30, true, None),
    ("bankName", 80, true, None),
    ("accountNumber", 40, true, None),
];

impl Fields {
    fn values(&self) -> [&str; 14] {
        [
            &self.name,
            &self.email,
            &self.address,
            &self.city,
            &self.postal_code,
            &self.contact_phone,
            &self.company_phone,
            &self.nib,
            &self.responsible_name,
            &self.identity_type,
            &self.identity_number,
            &self.tax_id,
            &self.bank_name,
            &self.account_number,
        ]
    }

    fn trimmed(&self) -> Self {
        let mut fields = self.clone();
        for value in [
            &mut fields.name,
            &mut fields.email,
            &mut fields.address,
            &mut fields.city,
            &mut fields.postal_code,
            &mut fields.contact_phone,
            &mut fields.company_phone,
            &mut fields.nib,
            &mut fields.responsible_name,
            &mut fields.identity_type,
            &mut fields.identity_number,
            &mut fields.tax_id,
            &mut fields.bank_name,
            &mut fields.account_number,
        ] {
            *value = value.trim().to_owned();
        }
        fields
    }

    /// The first value that breaks a rule. A draft may leave values empty, so only
    /// what is present is checked.
    fn invalid_field(&self, kind: Kind) -> Option<&'static str> {
        FIELDS
            .iter()
            .zip(self.values())
            .find(|((name, limit, _, only), value)| {
                value.chars().count() > *limit
                    || (!value.is_empty()
                        && (only.is_some_and(|only| only != kind) || !format_ok(name, value)))
            })
            .map(|((name, ..), _)| *name)
    }

    /// Values a complete application still lacks.
    fn missing(&self, kind: Kind) -> Vec<&'static str> {
        FIELDS
            .iter()
            .zip(self.values())
            .filter(|((_, _, required, only), value)| {
                *required && only.is_none_or(|only| only == kind) && value.is_empty()
            })
            .map(|((name, ..), _)| *name)
            .collect()
    }
}

fn digits_and(value: &str, extra: &[char]) -> bool {
    value.chars().any(|c| c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || extra.contains(&c))
}

fn format_ok(name: &str, value: &str) -> bool {
    match name {
        "email" => {
            let Some((local, domain)) = value.split_once('@') else {
                return false;
            };
            !local.is_empty()
                && !value.contains(char::is_whitespace)
                && !domain.contains('@')
                && domain.split_once('.').is_some_and(|(host, tld)| {
                    !host.is_empty() && !tld.is_empty() && !domain.ends_with('.')
                })
        }
        "postalCode" => value.len() == 5 && value.bytes().all(|b| b.is_ascii_digit()),
        "companyPhone" => digits_and(
            value.strip_prefix('+').unwrap_or(value),
            &[' ', '(', ')', '-'],
        ),
        "nib" => value.bytes().all(|b| b.is_ascii_digit()),
        "taxId" => digits_and(value, &[' ', '.', '-']),
        "accountNumber" => digits_and(value, &[' ', '-']),
        _ => !value.contains(char::is_control),
    }
}

/// `****` plus at most the last four digits. A value with fewer than five digits, or
/// with anything but digits and separators, is hidden entirely.
pub fn mask_number(raw: &str) -> String {
    if !raw
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b' ' | b'.' | b'-'))
    {
        return "****".to_owned();
    }
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    match digits.len().checked_sub(4).filter(|&start| start > 0) {
        Some(start) => format!("****{}", &digits[start..]),
        None => "****".to_owned(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentReceipt {
    pub id: String,
    pub kind: &'static str,
}

/// The newest complete submission. Times are WIB (`+07:00`).
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    pub round: i32,
    pub submitted_at: String,
    pub review_due_at: String,
    pub masked_tax_id: String,
    pub masked_account_number: String,
    /// The reviewer's decision on this round, once there is one.
    pub outcome: Option<String>,
    /// The reason the reviewer gave. The applicant is the only reader outside staff.
    pub reason: Option<String>,
    pub decided_at: Option<String>,
}

/// The owner's Hub profile contact, offered only while no answers are saved.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub address: String,
    pub city: String,
    pub postal_code: String,
    pub language: String,
    pub profile_version: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    pub organizer_id: String,
    pub application_id: String,
    pub kind: &'static str,
    pub status: String,
    /// 0 until the first save. A save must name the version it read.
    pub version: i64,
    pub editable: bool,
    pub fields: Fields,
    pub profile_version: Option<i64>,
    pub access_granted: bool,
    pub documents: Vec<DocumentReceipt>,
    pub contact: Option<Contact>,
    pub submission: Option<Round>,
    /// Every submitted round, oldest first, each with its result.
    pub rounds: Vec<Round>,
}

fn invalid(field: &str) -> CommandError {
    CommandError::validation(field, Message::new("error.organizer.invalidRequest"))
}

fn conflict(field: &str) -> CommandError {
    CommandError::conflict(field, Message::new("error.conflict"))
}

/// The application of one organizer, authorized for `access`. A client may also name
/// the application it believes it is editing. A different one is a refusal, so a form
/// opened for another organizer or round can never be written by mistake.
fn resolve(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    named: Option<&str>,
    access: Access,
) -> Result<Application, CommandError> {
    let stored: String = tx
        .query_opt(
            "SELECT id::text FROM organizers.applications
             WHERE organizer_id = (CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text END)::uuid",
            &[&organizer],
        )?
        .ok_or_else(CommandError::forbidden)?
        .try_get(0)?;
    if named.is_some_and(|named| !named.eq_ignore_ascii_case(&stored)) {
        return Err(CommandError::forbidden());
    }
    application(tx, account, organizer, &stored, access)
}

fn permitted(
    tx: &Tx<'_>,
    account: &str,
    app: &Application,
    permission: &str,
) -> Result<bool, CommandError> {
    match (TenantScope::Organizer {
        organizer_id: app.organizer_id.clone(),
    })
    .require_permission(tx, account, &app.organizer_id, permission)
    {
        Ok(()) => Ok(true),
        Err(CommandError::Forbidden { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

const WIB: &str = "'YYYY-MM-DD\"T\"HH24:MI:SS\"+07:00\"'";

fn load(tx: &Tx<'_>, account: &str, app: Application) -> Result<Form, CommandError> {
    let row = tx.query_opt(
        "SELECT version, name, email, address, city, postal_code, contact_phone,
                company_phone, nib, responsible_name, identity_type, identity_number,
                tax_id, bank_name, account_number, profile_version,
                access_granted_at IS NOT NULL
         FROM organizers.application_forms WHERE application_id = $1::text::uuid",
        &[&app.application_id],
    )?;
    let (version, fields, profile_version, access_granted) = match &row {
        Some(row) => (
            row.try_get(0)?,
            Fields {
                name: row.try_get(1)?,
                email: row.try_get(2)?,
                address: row.try_get(3)?,
                city: row.try_get(4)?,
                postal_code: row.try_get(5)?,
                contact_phone: row.try_get(6)?,
                company_phone: row.try_get(7)?,
                nib: row.try_get(8)?,
                responsible_name: row.try_get(9)?,
                identity_type: row.try_get(10)?,
                identity_number: row.try_get(11)?,
                tax_id: row.try_get(12)?,
                bank_name: row.try_get(13)?,
                account_number: row.try_get(14)?,
            },
            row.try_get(15)?,
            row.try_get(16)?,
        ),
        None => (0, Fields::default(), None, false),
    };
    // Once submitted the answers are read-only, so the page gets the masked summary
    // and not the full numbers.
    let fields = if editable(&app.status) {
        fields
    } else {
        Fields {
            identity_number: mask_number(&fields.identity_number),
            tax_id: mask_number(&fields.tax_id),
            account_number: mask_number(&fields.account_number),
            ..fields
        }
    };
    let documents = tx
        .query(
            "SELECT id::text, kind FROM organizers.application_documents
             WHERE application_id = $1::text::uuid AND superseded_at IS NULL
             ORDER BY uploaded_at, id",
            &[&app.application_id],
        )?
        .iter()
        .map(|row| {
            let kind: String = row.try_get(1)?;
            Ok(DocumentReceipt {
                id: row.try_get(0)?,
                kind: DocumentKind::parse(&kind)
                    .map(DocumentKind::as_str)
                    .ok_or_else(CommandError::forbidden)?,
            })
        })
        .collect::<Result<Vec<_>, CommandError>>()?;
    let rounds = tx
        .query(
            &format!(
                "SELECT r.round,
                        to_char(r.submitted_at AT TIME ZONE 'Asia/Jakarta', {WIB}),
                        to_char(r.review_due_at AT TIME ZONE 'Asia/Jakarta', {WIB}),
                        r.masked_tax_id, r.masked_account_number, d.outcome, d.reason,
                        to_char(d.decided_at AT TIME ZONE 'Asia/Jakarta', {WIB})
                 FROM organizers.application_rounds r
                 LEFT JOIN organizers.application_decisions d
                        ON d.application_id = r.application_id AND d.round = r.round
                       AND d.source_ref = 'console'
                 WHERE r.application_id = $1::text::uuid ORDER BY r.round"
            ),
            &[&app.application_id],
        )?
        .iter()
        .map(|row| {
            Ok::<_, postgres::Error>(Round {
                round: row.try_get(0)?,
                submitted_at: row.try_get(1)?,
                review_due_at: row.try_get(2)?,
                masked_tax_id: row.try_get(3)?,
                masked_account_number: row.try_get(4)?,
                outcome: row.try_get(5)?,
                reason: row.try_get(6)?,
                decided_at: row.try_get(7)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let submission = rounds.last().cloned();
    let contact = match (&row, &app.profile_ref) {
        (None, Some(profile)) if permitted(tx, account, &app, "organizers.profiles.read")? => tx
            .query_opt(
                "SELECT name, contact_person, phone, address, city, postal_code, language, version
                 FROM organizers.legacy_profiles WHERE legacy_user_id = $1",
                &[profile],
            )?
            .map(|row| {
                Ok::<_, postgres::Error>(Contact {
                    name: row.try_get(0)?,
                    contact_person: row.try_get(1)?,
                    phone: row.try_get(2)?,
                    address: row.try_get(3)?,
                    city: row.try_get(4)?,
                    postal_code: row.try_get(5)?,
                    language: row.try_get(6)?,
                    profile_version: row.try_get(7)?,
                })
            })
            .transpose()?,
        _ => None,
    };
    Ok(Form {
        organizer_id: app.organizer_id,
        application_id: app.application_id,
        kind: app.kind.as_str(),
        editable: editable(&app.status),
        status: app.status,
        version,
        fields,
        profile_version,
        access_granted,
        documents,
        contact,
        submission,
        rounds,
    })
}

/// The form the account may read for this organizer.
pub fn read(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    named: Option<&str>,
) -> Result<Form, CommandError> {
    let app = resolve(tx, account, organizer, named, Access::Read)?;
    load(tx, account, app)
}

/// What an editor sends when it saves.
pub struct Edit<'a> {
    /// The version the editor loaded (0 before the first save), so two tabs cannot
    /// overwrite each other.
    pub expected: i64,
    pub fields: &'a Fields,
    pub access_granted: bool,
    pub profile_version: Option<i64>,
}

/// Saves the answers as they stand, complete or not.
pub fn save(
    tx: &Tx<'_>,
    audit: &Audit,
    organizer: &str,
    named: &str,
    edit: Edit<'_>,
) -> Result<Form, CommandError> {
    let Edit {
        expected,
        fields,
        access_granted,
        profile_version,
    } = edit;
    let account = audit.user_id.as_str();
    let app = resolve(tx, account, organizer, Some(named), Access::Write)?;
    if !editable(&app.status) {
        return Err(conflict("status"));
    }
    let fields = fields.trimmed();
    if let Some(field) = fields.invalid_field(app.kind) {
        return Err(invalid(field));
    }
    if profile_version.is_some_and(|version| version < 0) {
        return Err(invalid("profileVersion"));
    }
    audit.set_context(tx, "organizer_application_save")?;
    let values = fields.values();
    let consent: Option<&str> = access_granted.then_some("now");
    let changed = if expected == 0 {
        tx.execute(
            "INSERT INTO organizers.application_forms
                 (application_id, organizer_id, name, email, address, city, postal_code,
                  contact_phone, company_phone, nib, responsible_name, identity_type,
                  identity_number, tax_id, bank_name, account_number, profile_version,
                  access_granted_at, updated_by)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11,
                     $12, $13, $14, $15, $16, $17,
                     CASE WHEN $18::text IS NULL THEN NULL ELSE clock_timestamp() END, $19)
             ON CONFLICT (application_id) DO NOTHING",
            &[
                &app.application_id,
                &app.organizer_id,
                &values[0],
                &values[1],
                &values[2],
                &values[3],
                &values[4],
                &values[5],
                &values[6],
                &values[7],
                &values[8],
                &values[9],
                &values[10],
                &values[11],
                &values[12],
                &values[13],
                &profile_version,
                &consent,
                &account,
            ],
        )?
    } else {
        tx.execute(
            "UPDATE organizers.application_forms SET
                 version = version + 1, name = $3, email = $4, address = $5, city = $6,
                 postal_code = $7, contact_phone = $8, company_phone = $9, nib = $10,
                 responsible_name = $11, identity_type = $12, identity_number = $13,
                 tax_id = $14, bank_name = $15, account_number = $16,
                 profile_version = coalesce($17, profile_version),
                 access_granted_at = CASE
                     WHEN $18::text IS NULL THEN NULL
                     ELSE coalesce(access_granted_at, clock_timestamp()) END,
                 updated_by = $19, updated_at = clock_timestamp()
             WHERE application_id = $1::text::uuid AND organizer_id = $2::text::uuid
               AND version = $20",
            &[
                &app.application_id,
                &app.organizer_id,
                &values[0],
                &values[1],
                &values[2],
                &values[3],
                &values[4],
                &values[5],
                &values[6],
                &values[7],
                &values[8],
                &values[9],
                &values[10],
                &values[11],
                &values[12],
                &values[13],
                &profile_version,
                &consent,
                &account,
                &expected,
            ],
        )?
    };
    if changed != 1 {
        return Err(conflict("version"));
    }
    load(tx, account, app)
}

/// Authorizes an upload before its file is inspected, with the write lock the
/// store itself needs. Taking a read lock first and the write lock later would let two
/// uploads of one application wait on each other. Returns the type of the applicant.
pub fn begin_upload(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    named: &str,
) -> Result<Kind, CommandError> {
    let app = resolve(tx, account, organizer, Some(named), Access::Write)?;
    if !editable(&app.status) {
        return Err(conflict("status"));
    }
    Ok(app.kind)
}

/// Stores a proof that the caller already inspected. A newer proof of the same kind
/// replaces the current one. The replaced copy is kept only when an earlier submitted
/// round used it, so a proof nobody submitted does not pile up.
pub fn store_document(
    tx: &Tx<'_>,
    audit: &Audit,
    organizer: &str,
    named: &str,
    kind: DocumentKind,
    media_type: &str,
    bytes: &[u8],
) -> Result<DocumentReceipt, CommandError> {
    let account = audit.user_id.as_str();
    let app = resolve(tx, account, organizer, Some(named), Access::Write)?;
    if !editable(&app.status) {
        return Err(conflict("status"));
    }
    if app.kind == Kind::Personal && kind == DocumentKind::Nib {
        return Err(invalid("kind"));
    }
    audit.set_context(tx, "organizer_application_document")?;
    tx.execute(
        "UPDATE organizers.application_documents SET superseded_at = clock_timestamp()
         WHERE application_id = $1::text::uuid AND kind = $2 AND superseded_at IS NULL",
        &[&app.application_id, &kind.as_str()],
    )?;
    // A replaced copy that no submitted round used is not kept.
    tx.execute(
        "DELETE FROM organizers.application_documents
         WHERE application_id = $1::text::uuid AND kind = $2
           AND superseded_at IS NOT NULL AND submitted_round IS NULL",
        &[&app.application_id, &kind.as_str()],
    )?;
    let id: String = tx
        .query_one(
            "INSERT INTO organizers.application_documents
                 (organizer_id, application_id, kind, media_type, size_bytes, sha256, content, uploaded_by)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4, octet_length($5::bytea),
                     sha256($5::bytea), $5::bytea, $6)
             RETURNING id::text",
            &[
                &app.organizer_id,
                &app.application_id,
                &kind.as_str(),
                &media_type,
                &bytes,
                &account,
            ],
        )?
        .try_get(0)?;
    Ok(DocumentReceipt {
        id,
        kind: kind.as_str(),
    })
}

/// A stored proof for its owner. An unknown id, another application's document and a
/// missing grant all return the same refusal.
pub fn document(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    named: &str,
    id: &str,
) -> Result<(String, Vec<u8>), CommandError> {
    let app = resolve(tx, account, organizer, Some(named), Access::Read)?;
    let row = tx
        .query_opt(
            "SELECT media_type, content FROM organizers.application_documents
             WHERE id = (CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text END)::uuid
               AND application_id = $2::text::uuid AND organizer_id = $3::text::uuid",
            &[&id, &app.application_id, &app.organizer_id],
        )?
        .ok_or_else(CommandError::forbidden)?;
    Ok((row.try_get(0)?, row.try_get(1)?))
}

/// Submits a complete application and starts review round `n`. `due` maps the arrival
/// time (Unix milliseconds) to the round's deadline. Repeating a submit that already
/// went through returns the same round, so a lost response can be retried.
pub fn submit(
    tx: &Tx<'_>,
    audit: &Audit,
    organizer: &str,
    named: &str,
    now_ms: i64,
    due: impl FnOnce(i64) -> Option<i64>,
) -> Result<Form, CommandError> {
    let account = audit.user_id.as_str();
    let app = resolve(tx, account, organizer, Some(named), Access::Write)?;
    // A retry after the round was assigned still finds the round it started.
    if matches!(app.status.as_str(), "submitted" | "under_review") {
        return load(tx, account, app);
    }
    if !editable(&app.status) {
        return Err(conflict("status"));
    }
    let form = load(tx, account, app.clone())?;
    let mut missing = if form.version == 0 {
        FIELDS
            .iter()
            .filter(|(_, _, required, only)| *required && only.is_none_or(|only| only == app.kind))
            .map(|(name, ..)| *name)
            .collect()
    } else {
        form.fields.missing(app.kind)
    };
    if !form.access_granted {
        missing.push("accessGranted");
    }
    for kind in required_documents(app.kind) {
        if !form.documents.iter().any(|d| d.kind == kind.as_str()) {
            missing.push(kind.as_str());
        }
    }
    if !missing.is_empty() {
        return Err(CommandError::validation(
            "fields",
            Message::new("error.organizer.incomplete").with("fields", missing.join(",")),
        ));
    }
    let due_ms = due(now_ms)
        .filter(|&due_ms| due_ms > now_ms)
        .ok_or_else(|| invalid("deadline"))?;
    audit.set_context(tx, "organizer_application_submit")?;
    let round: i32 = tx
        .query_one(
            "SELECT coalesce(max(round), 0) + 1 FROM organizers.application_rounds
             WHERE application_id = $1::text::uuid",
            &[&app.application_id],
        )?
        .try_get(0)?;
    tx.execute(
        "INSERT INTO organizers.application_rounds
             (application_id, organizer_id, round, submitted_at, review_due_at,
              masked_tax_id, masked_account_number, submitted_by)
         VALUES ($1::text::uuid, $2::text::uuid, $3, to_timestamp($4::bigint / 1000.0),
                 to_timestamp($5::bigint / 1000.0), $6, $7, $8)",
        &[
            &app.application_id,
            &app.organizer_id,
            &round,
            &now_ms,
            &due_ms,
            &mask_number(&form.fields.tax_id),
            &mask_number(&form.fields.account_number),
            &account,
        ],
    )?;
    // The proofs in force now belong to this round and are kept when replaced later.
    tx.execute(
        "UPDATE organizers.application_documents SET submitted_round = $2
         WHERE application_id = $1::text::uuid AND superseded_at IS NULL
           AND submitted_round IS NULL",
        &[&app.application_id, &round],
    )?;
    tx.execute(
        "UPDATE organizers.applications SET status = 'submitted' WHERE id = $1::text::uuid",
        &[&app.application_id],
    )?;
    load(
        tx,
        account,
        Application {
            status: "submitted".into(),
            ..app
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn organization() -> Fields {
        Fields {
            name: "PT Contoh".into(),
            email: "kontak@contoh.test".into(),
            address: "Jalan Fixture 1".into(),
            company_phone: "+62 21 5550100".into(),
            nib: "1234567890123".into(),
            responsible_name: "Penanggung Jawab".into(),
            identity_type: "KTP".into(),
            identity_number: "3171000000000001".into(),
            tax_id: "01.234.567.8-901.000".into(),
            bank_name: "Bank Contoh".into(),
            account_number: "0000-0000-4321".into(),
            ..Fields::default()
        }
    }

    #[test]
    fn a_draft_may_be_empty_but_never_malformed() {
        assert_eq!(Fields::default().invalid_field(Kind::Personal), None);
        for (field, change) in [
            (
                "email",
                Fields {
                    email: "bukan-email".into(),
                    ..Fields::default()
                },
            ),
            (
                "postalCode",
                Fields {
                    postal_code: "123".into(),
                    ..Fields::default()
                },
            ),
            (
                "taxId",
                Fields {
                    tax_id: "abc".into(),
                    ..Fields::default()
                },
            ),
            (
                "accountNumber",
                Fields {
                    account_number: "12ab".into(),
                    ..Fields::default()
                },
            ),
            (
                "name",
                Fields {
                    name: "x".repeat(81),
                    ..Fields::default()
                },
            ),
            (
                "address",
                Fields {
                    address: "a\nb".into(),
                    ..Fields::default()
                },
            ),
        ] {
            assert_eq!(change.invalid_field(Kind::Personal), Some(field), "{field}");
        }
        assert_eq!(organization().invalid_field(Kind::Organization), None);
    }

    #[test]
    fn company_fields_belong_to_organization_only() {
        let fields = organization();
        assert_eq!(fields.invalid_field(Kind::Personal), Some("companyPhone"));
        let personal = Fields {
            company_phone: String::new(),
            nib: String::new(),
            responsible_name: String::new(),
            ..fields
        };
        assert_eq!(personal.invalid_field(Kind::Personal), None);
        assert!(personal.missing(Kind::Personal).is_empty());
        assert_eq!(
            Fields::default().missing(Kind::Personal),
            [
                "name",
                "email",
                "address",
                "identityType",
                "identityNumber",
                "taxId",
                "bankName",
                "accountNumber"
            ]
        );
    }

    #[test]
    fn organization_needs_a_company_phone_apart_from_the_contact_phone() {
        let fields = Fields {
            company_phone: String::new(),
            contact_phone: "0812".into(),
            ..organization()
        };
        assert_eq!(fields.missing(Kind::Organization), ["companyPhone"]);
    }

    #[test]
    fn documents_follow_the_kind() {
        assert_eq!(required_documents(Kind::Personal).len(), 3);
        assert!(!required_documents(Kind::Personal).contains(&DocumentKind::Nib));
        assert!(required_documents(Kind::Organization).contains(&DocumentKind::Nib));
        assert_eq!(DocumentKind::parse("passport"), None);
    }

    #[test]
    fn numbers_show_at_most_four_trailing_digits() {
        assert_eq!(mask_number("01.234.567.8-901.000"), "****1000");
        assert_eq!(mask_number("0000-0000-4321"), "****4321");
        for short in ["", "1234", "12 34", "12-3"] {
            assert_eq!(mask_number(short), "****", "{short}");
        }
        assert_eq!(mask_number("12345"), "****2345");
        assert_eq!(mask_number("BCA 1234567"), "****");
    }
}
