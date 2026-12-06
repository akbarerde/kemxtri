//! Boundary for private organizer verification documents. The caller resolves
//! grants and document records in Core before handing off to private storage.

use kemxtri_organizer::application_form::mask_number;
use serde::Serialize;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OrganizerKind {
    Personal,
    Organization,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentKind {
    Identity,
    Bank,
    Tax,
    Nib,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DocumentScope {
    pub organizer_id: Uuid,
    pub application_id: Uuid,
    pub kind: OrganizerKind,
}

pub enum DocumentAccess {
    Owner { can_edit: bool },
    AssignedReviewer,
}

/// Constructed from an authenticated, current owner membership or case
/// assignment, never from an upload body or an asserted client role.
pub struct DocumentGrant {
    pub actor_id: Uuid,
    pub scope: DocumentScope,
    pub access: DocumentAccess,
    pub expires_at_ms: i64,
}

impl DocumentGrant {
    fn allows(&self, actor_id: Uuid, scope: DocumentScope, now_ms: i64) -> bool {
        self.actor_id == actor_id && self.scope == scope && now_ms < self.expires_at_ms
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentMedia {
    Pdf,
    Jpeg,
    Png,
}

impl DocumentMedia {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
        }
    }

    fn recognize(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"%PDF-") {
            Some(Self::Pdf)
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else {
            None
        }
    }

    fn has_complete_envelope(self, bytes: &[u8]) -> bool {
        match self {
            Self::Pdf => bytes.trim_ascii_end().ends_with(b"%%EOF"),
            Self::Jpeg => bytes.len() > 4 && bytes.ends_with(b"\xff\xd9"),
            Self::Png => bytes.len() > 20 && bytes.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DocumentError {
    Forbidden,
    UnsupportedKind,
    Empty,
    TooLarge,
    Unsupported,
    InvalidFile,
    InspectionUnavailable,
}

/// Structural validation and active-content policy for the exact bytes
/// supplied. Unavailable inspection fails closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectionError {
    Rejected,
    Unavailable,
}

pub struct Upload<'a> {
    pub scope: DocumentScope,
    pub kind: DocumentKind,
    pub content_type: &'a str,
    pub bytes: &'a [u8],
}

/// May be passed to the private storage adapter only after successful
/// authorization and content inspection.
pub struct InspectedUpload<'a> {
    scope: DocumentScope,
    kind: DocumentKind,
    media: DocumentMedia,
    bytes: &'a [u8],
}

impl<'a> InspectedUpload<'a> {
    pub fn scope(&self) -> DocumentScope {
        self.scope
    }

    pub fn media(&self) -> DocumentMedia {
        self.media
    }

    pub fn kind(&self) -> DocumentKind {
        self.kind
    }

    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }
}

/// What the bytes of one proof must satisfy, whoever sends them: a kind the organizer
/// type uses, a size within the limit, a declared type that matches the bytes, a
/// complete file, and the content inspector. Unavailable inspection fails closed.
pub fn inspect_content(
    organizer: OrganizerKind,
    kind: DocumentKind,
    max_attachment_bytes: usize,
    content_type: &str,
    bytes: &[u8],
    inspect: impl FnOnce(DocumentMedia, &[u8]) -> Result<(), InspectionError>,
) -> Result<DocumentMedia, DocumentError> {
    if organizer == OrganizerKind::Personal && kind == DocumentKind::Nib {
        return Err(DocumentError::UnsupportedKind);
    }
    if bytes.is_empty() {
        return Err(DocumentError::Empty);
    }
    if bytes.len() > max_attachment_bytes {
        return Err(DocumentError::TooLarge);
    }
    let media = DocumentMedia::recognize(bytes)
        .filter(|media| media.content_type() == content_type)
        .ok_or(DocumentError::Unsupported)?;
    if !media.has_complete_envelope(bytes) {
        return Err(DocumentError::InvalidFile);
    }
    inspect(media, bytes).map_err(|error| match error {
        InspectionError::Rejected => DocumentError::InvalidFile,
        InspectionError::Unavailable => DocumentError::InspectionUnavailable,
    })?;
    Ok(media)
}

pub fn inspect_upload<'a>(
    actor_id: Uuid,
    grant: &DocumentGrant,
    now_ms: i64,
    max_attachment_bytes: usize,
    upload: Upload<'a>,
    inspect: impl FnOnce(DocumentMedia, &[u8]) -> Result<(), InspectionError>,
) -> Result<InspectedUpload<'a>, DocumentError> {
    if !grant.allows(actor_id, upload.scope, now_ms)
        || !matches!(grant.access, DocumentAccess::Owner { can_edit: true })
    {
        return Err(DocumentError::Forbidden);
    }
    let media = inspect_content(
        upload.scope.kind,
        upload.kind,
        max_attachment_bytes,
        upload.content_type,
        upload.bytes,
        inspect,
    )?;
    Ok(InspectedUpload {
        scope: upload.scope,
        kind: upload.kind,
        media,
        bytes: upload.bytes,
    })
}

/// Resolved privately from the opaque ID. A storage key is an implementation
/// detail of the repository and is not part of the response.
pub struct StoredDocument {
    pub id: Uuid,
    pub scope: DocumentScope,
    pub kind: DocumentKind,
    pub media: DocumentMedia,
}

impl StoredDocument {
    pub fn receipt(&self) -> DocumentReceipt {
        DocumentReceipt {
            id: self.id.to_string(),
            kind: self.kind,
        }
    }
}

pub struct PrivateDownload {
    pub content_type: &'static str,
    pub content_disposition: &'static str,
    pub cache_control: &'static str,
    pub content_type_options: &'static str,
}

pub fn authorize_download(
    actor_id: Uuid,
    grant: &DocumentGrant,
    now_ms: i64,
    scope: DocumentScope,
    id: Uuid,
    document: &StoredDocument,
) -> Result<PrivateDownload, DocumentError> {
    if id != document.id || scope != document.scope || !grant.allows(actor_id, scope, now_ms) {
        return Err(DocumentError::Forbidden);
    }
    Ok(PrivateDownload {
        content_type: document.media.content_type(),
        content_disposition: "attachment",
        cache_control: "private, no-store",
        content_type_options: "nosniff",
    })
}

#[derive(Serialize)]
pub struct DocumentReceipt {
    id: String,
    kind: DocumentKind,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskedNumbers {
    masked_tax_id: String,
    masked_account_number: String,
}

pub fn masked_numbers(tax_id: &str, account_number: &str) -> MaskedNumbers {
    MaskedNumbers {
        masked_tax_id: mask_number(tax_id),
        masked_account_number: mask_number(account_number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::{Value, json};

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../tests/contract/fixtures/f01-10/onboarding-documents.json"
        ))
        .unwrap()
    }

    fn id(value: &Value) -> Uuid {
        Uuid::parse_str(value.as_str().unwrap()).unwrap()
    }

    fn scope(value: &Value) -> DocumentScope {
        let kind = match value["kind"].as_str().unwrap() {
            "personal" => OrganizerKind::Personal,
            "organization" => OrganizerKind::Organization,
            _ => panic!("unexpected fixture kind"),
        };
        DocumentScope {
            organizer_id: id(&value["organizerId"]),
            application_id: id(&value["applicationId"]),
            kind,
        }
    }

    fn grant(fixture: &Value, name: &str) -> DocumentGrant {
        let grant = &fixture["grants"][name];
        let access = match grant["role"].as_str().unwrap() {
            "owner" => DocumentAccess::Owner {
                can_edit: grant["canEdit"].as_bool().unwrap(),
            },
            "assignedReviewer" => DocumentAccess::AssignedReviewer,
            _ => panic!("unexpected fixture role"),
        };
        DocumentGrant {
            actor_id: id(&fixture["actors"][name]),
            scope: scope(&fixture["scopes"][grant["scope"].as_str().unwrap()]),
            access,
            expires_at_ms: grant["expiresAtMs"].as_i64().unwrap(),
        }
    }

    #[test]
    fn authorizes_only_the_owner_or_assigned_reviewer_for_the_exact_document_scope() {
        let fixture = fixture();
        let a = scope(&fixture["scopes"]["a"]);
        let owner = grant(&fixture, "ownerA");
        let other = grant(&fixture, "ownerB");
        let reviewer = grant(&fixture, "reviewerA");
        let doc = StoredDocument {
            id: id(&fixture["document"]["id"]),
            scope: a,
            kind: DocumentKind::Identity,
            media: DocumentMedia::Png,
        };
        let other_doc = StoredDocument {
            id: id(&fixture["otherDocument"]["id"]),
            scope: scope(&fixture["scopes"]["b"]),
            kind: DocumentKind::Nib,
            media: DocumentMedia::Png,
        };
        for allowed in [&owner, &reviewer] {
            let download =
                authorize_download(allowed.actor_id, allowed, 1000, a, doc.id, &doc).unwrap();
            assert_eq!(download.content_type, "image/png");
            assert_eq!(download.cache_control, "private, no-store");
            assert_eq!(download.content_disposition, "attachment");
            assert_eq!(download.content_type_options, "nosniff");
        }
        let wrong_round = DocumentScope {
            application_id: Uuid::nil(),
            ..a
        };
        for (actor, grant, now, requested, document_id) in [
            (other.actor_id, &other, 1000, a, doc.id),
            (other.actor_id, &owner, 1000, a, doc.id),
            (reviewer.actor_id, &reviewer, 2000, a, doc.id),
            (reviewer.actor_id, &reviewer, 1000, wrong_round, doc.id),
            (owner.actor_id, &owner, 1000, a, Uuid::nil()),
        ] {
            assert!(matches!(
                authorize_download(actor, grant, now, requested, document_id, &doc),
                Err(DocumentError::Forbidden)
            ));
        }
        assert!(
            authorize_download(
                other.actor_id,
                &other,
                1000,
                other.scope,
                other_doc.id,
                &other_doc
            )
            .is_ok()
        );
        assert!(matches!(
            authorize_download(
                reviewer.actor_id,
                &reviewer,
                1000,
                other.scope,
                other_doc.id,
                &other_doc
            ),
            Err(DocumentError::Forbidden)
        ));
    }

    #[test]
    fn bounds_and_checks_bytes_before_calling_the_inspector() {
        let fixture = fixture();
        let doc = &fixture["document"];
        let image = STANDARD.decode(doc["base64"].as_str().unwrap()).unwrap();
        let owner = grant(&fixture, "ownerA");
        let other = grant(&fixture, "ownerB");
        let reviewer = grant(&fixture, "reviewerA");
        let max = fixture["maxAttachmentBytes"].as_u64().unwrap() as usize;
        let now_ms = fixture["nowMs"].as_i64().unwrap();
        let upload = |kind, mime, bytes| Upload {
            scope: owner.scope,
            kind,
            content_type: mime,
            bytes,
        };
        let mime = doc["mediaType"].as_str().unwrap();
        for (grant, limit, request, expected) in [
            (
                &other,
                max,
                upload(DocumentKind::Identity, mime, &image),
                DocumentError::Forbidden,
            ),
            (
                &reviewer,
                max,
                upload(DocumentKind::Identity, mime, &image),
                DocumentError::Forbidden,
            ),
            (
                &owner,
                max,
                upload(DocumentKind::Nib, mime, &image),
                DocumentError::UnsupportedKind,
            ),
            (
                &owner,
                max,
                upload(DocumentKind::Identity, mime, &[]),
                DocumentError::Empty,
            ),
            (
                &owner,
                image.len() - 1,
                upload(DocumentKind::Identity, mime, &image),
                DocumentError::TooLarge,
            ),
            (
                &owner,
                max,
                upload(DocumentKind::Identity, "application/pdf", &image),
                DocumentError::Unsupported,
            ),
            (
                &owner,
                max,
                upload(DocumentKind::Identity, mime, &image[..8]),
                DocumentError::InvalidFile,
            ),
        ] {
            let result = inspect_upload(grant.actor_id, grant, now_ms, limit, request, |_, _| {
                panic!("preflight must run before inspection")
            });
            assert_eq!(result.err(), Some(expected));
        }
        for (error, expected) in [
            (InspectionError::Rejected, DocumentError::InvalidFile),
            (
                InspectionError::Unavailable,
                DocumentError::InspectionUnavailable,
            ),
        ] {
            let result = inspect_upload(
                owner.actor_id,
                &owner,
                now_ms,
                max,
                upload(DocumentKind::Identity, mime, &image),
                |_, _| Err(error),
            );
            assert_eq!(result.err(), Some(expected));
        }
        let accepted = inspect_upload(
            owner.actor_id,
            &owner,
            now_ms,
            max,
            upload(DocumentKind::Identity, mime, &image),
            |media, bytes| {
                assert_eq!(media, DocumentMedia::Png);
                assert_eq!(bytes, image);
                Ok(())
            },
        )
        .unwrap();
        assert!(accepted.scope() == owner.scope);
        assert_eq!(accepted.bytes(), image);
        let stored = StoredDocument {
            id: id(&doc["id"]),
            scope: accepted.scope(),
            kind: accepted.kind(),
            media: accepted.media(),
        };
        assert_eq!(
            serde_json::to_value(stored.receipt()).unwrap(),
            json!({ "id": doc["id"], "kind": "identity" })
        );
    }

    #[test]
    fn projects_only_masked_numbers_in_a_summary() {
        let fixture = fixture();
        let summary = &fixture["summary"];
        let masked = masked_numbers(
            summary["syntheticTaxId"].as_str().unwrap(),
            summary["syntheticAccountNumber"].as_str().unwrap(),
        );
        assert_eq!(
            serde_json::to_value(masked).unwrap(),
            json!({
                "maskedTaxId": summary["maskedTaxId"],
                "maskedAccountNumber": summary["maskedAccountNumber"],
            })
        );
        assert_eq!(mask_number("1234"), "****");
        assert_eq!(mask_number("synthetic-123456"), "****");
    }
}
