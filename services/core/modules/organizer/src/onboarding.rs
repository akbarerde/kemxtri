//! F02-01: organizer contexts, owner membership and draft applications.
//!
//! An account is the buyer identity. An organizer is a tenant that accounts join
//! through a membership. A Hub profile (`organizer.profiles.user_id`) proves only who
//! the profile belongs to, so nothing here derives a membership, grant or approval
//! from it. The owner membership and its grants are written in the same transaction
//! that creates the organizer and its draft, and the organizer and application a
//! caller names are always resolved from storage, never taken from the client.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, error::CommandError};

use crate::tenant::TenantScope;

/// What the creating owner may do while the application is a draft: fill in the
/// application and prepare private Activities and wristband designs (F02-05). Anything
/// that moves money or publishes needs its own grant after approval; the Activity
/// migration adds `activities.publish` when the application is approved.
pub const OWNER_PERMISSIONS: [&str; 8] = [
    "organizers.profiles.read",
    "organizers.profiles.write",
    "organizers.applications.read",
    "organizers.applications.write",
    "activities.read",
    "activities.create",
    "activities.edit",
    "wristbands.orders.create",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Personal,
    Organization,
}

impl Kind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "personal" => Some(Self::Personal),
            "organization" => Some(Self::Organization),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Personal => "personal",
            Self::Organization => "organization",
        }
    }
}

/// An organizer the account belongs to through an active membership.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Context {
    pub organizer_id: String,
    /// `None` for a tenant that existed before applications and has not been asked yet.
    pub kind: Option<String>,
    pub role: String,
    pub application_id: Option<String>,
    pub status: Option<String>,
    pub permissions: Vec<String>,
}

/// Active memberships of a verified, enabled account, oldest organizer first.
/// A buyer who belongs to no organizer gets an empty list and keeps buyer access.
pub fn contexts(tx: &Tx<'_>, account_id: &str) -> Result<Vec<Context>, CommandError> {
    tx.query(
        "SELECT o.id::text, o.kind, m.role, a.id::text, a.status,
                coalesce(array_agg(p.permission ORDER BY p.permission)
                         FILTER (WHERE p.permission IS NOT NULL), ARRAY[]::text[])
         FROM accounts.users u
         JOIN identity.user_refs i ON i.legacy_user_id = u.id
         JOIN organizers.memberships m ON m.user_id = i.id AND m.revoked_at IS NULL
         JOIN organizers.organizers o ON o.id = m.organizer_id
         LEFT JOIN organizers.applications a ON a.organizer_id = o.id
         LEFT JOIN organizers.membership_permissions p ON p.membership_id = m.id
         WHERE u.id = $1 AND u.verified AND NOT u.disabled
         GROUP BY o.id, o.kind, o.created_at, m.role, a.id, a.status
         ORDER BY o.created_at, o.id",
        &[&account_id],
    )?
    .iter()
    .map(|row| {
        Ok(Context {
            organizer_id: row.try_get(0)?,
            kind: row.try_get(1)?,
            role: row.try_get(2)?,
            application_id: row.try_get(3)?,
            status: row.try_get(4)?,
            permissions: row.try_get(5)?,
        })
    })
    .collect::<Result<_, postgres::Error>>()
    .map_err(Into::into)
}

/// Open drafts one account may own. A client cannot open organizers without limit.
pub const MAX_OPEN_DRAFTS: i64 = 10;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    pub organizer_id: String,
    pub application_id: String,
    pub kind: Kind,
    pub status: String,
    /// True when the key had already created this draft.
    pub replayed: bool,
}

fn invalid(field: &str) -> CommandError {
    CommandError::validation(field, Message::new("error.organizer.invalidRequest"))
}

/// Creates a Personal or Organization draft for the acting account together with the
/// organizer and the owner membership, atomically. Repeating a key returns the same
/// draft while the membership is still active, and a key reused for another kind is
/// a conflict. Only a verified, enabled, linked, non-staff account can start one.
pub fn start_draft(
    tx: &Tx<'_>,
    audit: &Audit,
    key: &str,
    kind: Kind,
) -> Result<Draft, CommandError> {
    if key.is_empty() || key != key.trim() || key.chars().count() > 100 {
        return Err(invalid("idempotencyKey"));
    }
    let account = audit.user_id.as_str();
    let Some(user) = tx.query_opt(
        "SELECT i.id::text FROM accounts.users u
         JOIN identity.user_refs i ON i.legacy_user_id = u.id
         WHERE u.id = $1 AND u.verified AND NOT u.disabled AND u.kind <> 'internal'
         FOR SHARE OF u, i",
        &[&account],
    )?
    else {
        return Err(CommandError::forbidden());
    };
    let user: String = user.try_get(0)?;
    // Same-key retries wait for each other, so only one creates the draft.
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&format!("organizers.draft:{user}:{key}")],
    )?;
    if let Some(row) = tx.query_opt(
        "SELECT o.kind, o.organizer_id::text, o.application_id::text, a.status,
                EXISTS (SELECT FROM organizers.memberships m
                        WHERE m.organizer_id = o.organizer_id
                          AND m.user_id = o.user_id AND m.revoked_at IS NULL)
         FROM organizers.draft_operations o
         JOIN organizers.applications a ON a.id = o.application_id
         WHERE o.user_id = $1::text::uuid AND o.idempotency_key = $2",
        &[&user, &key],
    )? {
        let earlier: String = row.try_get(0)?;
        if earlier != kind.as_str() {
            return Err(CommandError::conflict(
                "idempotencyKey",
                Message::new("error.conflict"),
            ));
        }
        if !row.try_get::<_, bool>(4)? {
            return Err(CommandError::forbidden());
        }
        return Ok(Draft {
            organizer_id: row.try_get(1)?,
            application_id: row.try_get(2)?,
            kind,
            status: row.try_get(3)?,
            replayed: true,
        });
    }
    // Drafts with different keys also wait for each other, so the cap holds under
    // parallel requests. The key lock is always taken first.
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&format!("organizers.draft-cap:{user}")],
    )?;
    let open: i64 = tx
        .query_one(
            "SELECT count(*) FROM organizers.applications a
             JOIN organizers.memberships m ON m.organizer_id = a.organizer_id
              AND m.role = 'owner' AND m.revoked_at IS NULL
             WHERE m.user_id = $1::text::uuid AND a.status = 'draft'",
            &[&user],
        )?
        .try_get(0)?;
    if open >= MAX_OPEN_DRAFTS {
        return Err(CommandError::conflict(
            "kind",
            Message::new("error.conflict"),
        ));
    }
    audit.set_context(tx, "organizer_draft_start")?;
    let organizer: String = tx
        .query_one(
            "INSERT INTO organizers.organizers (kind) VALUES ($1) RETURNING id::text",
            &[&kind.as_str()],
        )?
        .try_get(0)?;
    let membership: String = tx
        .query_one(
            "INSERT INTO organizers.memberships (organizer_id, user_id, role)
             VALUES ($1::text::uuid, $2::text::uuid, 'owner') RETURNING id::text",
            &[&organizer, &user],
        )?
        .try_get(0)?;
    for permission in OWNER_PERMISSIONS {
        tx.execute(
            "INSERT INTO organizers.membership_permissions (membership_id, permission)
             VALUES ($1::text::uuid, $2)",
            &[&membership, &permission],
        )?;
    }
    let application: String = tx
        .query_one(
            "INSERT INTO organizers.applications (organizer_id, kind, created_by, legacy_user_id)
             VALUES ($1::text::uuid, $2, $3,
                     (SELECT legacy_user_id FROM organizers.legacy_profiles WHERE legacy_user_id = $3))
             RETURNING id::text",
            &[&organizer, &kind.as_str(), &account],
        )?
        .try_get(0)?;
    tx.execute(
        "INSERT INTO organizers.draft_operations
             (user_id, idempotency_key, kind, organizer_id, application_id)
         VALUES ($1::text::uuid, $2, $3, $4::text::uuid, $5::text::uuid)",
        &[&user, &key, &kind.as_str(), &organizer, &application],
    )?;
    Ok(Draft {
        organizer_id: organizer,
        application_id: application,
        kind,
        status: "draft".into(),
        replayed: false,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    Read,
    Write,
}

impl Access {
    const fn permission(self) -> &'static str {
        match self {
            Self::Read => "organizers.applications.read",
            Self::Write => "organizers.applications.write",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Application {
    pub organizer_id: String,
    pub application_id: String,
    pub kind: Kind,
    pub status: String,
    /// The owner's Hub profile for contact prefill, if the owner had one.
    pub profile_ref: Option<String>,
}

/// Resolves an application for the acting account. The organizer is read from the
/// stored application and checked against the selected one, the account's active
/// membership and its explicit grant in this transaction. An unknown id, another
/// organizer's application, a revoked membership and a missing grant all return the
/// same refusal, so a caller learns nothing about other tenants. A write keeps the
/// row locked until the transaction ends.
pub fn application(
    tx: &Tx<'_>,
    account_id: &str,
    selected_organizer: &str,
    application_id: &str,
    access: Access,
) -> Result<Application, CommandError> {
    let stored = tx
        .query_opt(
            "SELECT organizer_id::text FROM organizers.applications
             WHERE id = (CASE WHEN pg_input_is_valid($1::text, 'uuid') THEN $1::text END)::uuid",
            &[&application_id],
        )?
        .ok_or_else(CommandError::forbidden)?;
    let organizer: String = stored.try_get(0)?;
    TenantScope::Organizer {
        organizer_id: organizer.clone(),
    }
    .require_permission(tx, account_id, selected_organizer, access.permission())?;
    let lock = match access {
        Access::Read => "FOR SHARE",
        Access::Write => "FOR UPDATE",
    };
    let row = tx
        .query_opt(
            &format!(
                "SELECT organizer_id::text, id::text, kind, status, legacy_user_id
                 FROM organizers.applications
                 WHERE id = $1::text::uuid AND organizer_id = $2::text::uuid {lock}"
            ),
            &[&application_id, &organizer],
        )?
        .ok_or_else(CommandError::forbidden)?;
    let kind: String = row.try_get(2)?;
    Ok(Application {
        organizer_id: row.try_get(0)?,
        application_id: row.try_get(1)?,
        kind: Kind::parse(&kind).ok_or_else(CommandError::forbidden)?,
        status: row.try_get(3)?,
        profile_ref: row.try_get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_round_trip_and_reject_other_values() {
        for kind in [Kind::Personal, Kind::Organization] {
            assert_eq!(Kind::parse(kind.as_str()), Some(kind));
        }
        for value in ["", "Personal", "business", " personal"] {
            assert_eq!(Kind::parse(value), None, "{value:?}");
        }
    }

    #[test]
    fn owner_grants_exclude_money_and_publication() {
        assert!(OWNER_PERMISSIONS.iter().all(|permission| {
            !permission.contains("bank")
                && !permission.contains("payout")
                && !permission.contains("publish")
                && !permission.ends_with(".pay")
        }));
    }
}
