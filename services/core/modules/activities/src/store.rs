//! Storage use cases, each on the caller's transaction.
//!
//! The caller has already checked the tenant grant for the exact organizer or Activity
//! (`kemxtri_organizer::tenant`), in this same transaction. Every statement here also
//! keys on the pair (organizer, Activity), so an identifier that belongs to another
//! organizer finds no row and gets the same refusal as a missing one. Writes take a
//! per-Activity advisory lock before they read, so two editors cannot interleave.

use jiff::Timestamp;
use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use postgres::Row;
use uuid::Uuid;

use crate::{
    Activity, ActivityDetails, ActivityRecord, ActivityScope, ActivityStatus, DraftInput, Invalid,
    PublicActivity, Refusal, SaleAvailability, Schedule, TicketType, Verification, Visibility,
};

/// Organizers may hold this many Activities, so one tenant cannot grow without bound.
pub const MAX_ACTIVITIES_PER_ORGANIZER: i64 = 200;
const MAX_PUBLIC_LISTING: i64 = 100;
pub const MAX_MEDIA_BYTES: usize = 2 * 1024 * 1024;

/// A use case that did not succeed.
#[derive(Debug)]
pub enum Failure {
    Command(CommandError),
    /// A publication rule the Activity does not meet.
    Refused(Refusal),
    /// An input rule the request breaks.
    Invalid(Invalid),
    /// The caller edited an older revision, or an unsupported media type.
    Stale,
    UnsupportedMedia,
}

impl From<CommandError> for Failure {
    fn from(error: CommandError) -> Self {
        Self::Command(error)
    }
}

impl From<postgres::Error> for Failure {
    fn from(error: postgres::Error) -> Self {
        Self::Command(error.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Profile,
    Banner,
}

impl MediaKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "profile" => Some(Self::Profile),
            "banner" => Some(Self::Banner),
            _ => None,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Banner => "banner",
        }
    }
}

/// An Activity with its ticket types.
#[derive(Clone, Debug)]
pub struct Stored {
    pub record: ActivityRecord,
    pub tickets: Vec<TicketType>,
}

#[derive(Clone, Debug)]
pub struct Created {
    pub activity_id: Uuid,
    /// True when the key had already created this draft.
    pub replayed: bool,
}

fn micros(timestamp: Timestamp) -> i64 {
    timestamp.as_microsecond()
}

fn instant(micros: i64) -> Result<Timestamp, CommandError> {
    Timestamp::from_microsecond(micros)
        .map_err(|error| CommandError::database(format!("stored instant out of range: {error}")))
}

/// A malformed or foreign identifier is the same refusal as a missing Activity.
fn id(text: &str) -> Result<Uuid, CommandError> {
    Uuid::parse_str(text).map_err(|_| CommandError::forbidden())
}

const EPOCH_MICROS: &str = "(extract(epoch FROM {})*1000000)::bigint";

fn epoch(column: &str) -> String {
    EPOCH_MICROS.replace("{}", column)
}

fn columns() -> String {
    format!(
        "a.id::text, a.organizer_id::text, a.status, a.visibility, a.name, a.description,
         a.location, a.venue, {start}, {end}, a.time_zone, a.revision,
         EXISTS (SELECT FROM activities.media m WHERE m.activity_id = a.id AND m.kind = 'profile'),
         EXISTS (SELECT FROM activities.media m WHERE m.activity_id = a.id AND m.kind = 'banner')",
        start = epoch("a.scheduled_start_at"),
        end = epoch("a.scheduled_end_at"),
    )
}

fn record(row: &Row) -> Result<ActivityRecord, CommandError> {
    let corrupt = |what: &str| CommandError::database(format!("stored activity: {what}"));
    let scope = ActivityScope {
        activity_id: Uuid::parse_str(&row.try_get::<_, String>(0)?).map_err(|_| corrupt("id"))?,
        organizer_id: Uuid::parse_str(&row.try_get::<_, String>(1)?)
            .map_err(|_| corrupt("organizer"))?,
    };
    let status: String = row.try_get(2)?;
    let visibility: String = row.try_get(3)?;
    let start: Option<i64> = row.try_get(8)?;
    let end: Option<i64> = row.try_get(9)?;
    let zone: Option<String> = row.try_get(10)?;
    let schedule = match (start, zone) {
        (Some(start), Some(zone)) => Some(
            Schedule::from_instants(instant(start)?, end.map(instant).transpose()?, &zone)
                .map_err(|_| corrupt("schedule"))?,
        ),
        _ => None,
    };
    Ok(ActivityRecord {
        activity: Activity {
            scope,
            status: ActivityStatus::parse(&status).ok_or_else(|| corrupt("status"))?,
            visibility: Visibility::parse(&visibility).ok_or_else(|| corrupt("visibility"))?,
            schedule,
        },
        details: ActivityDetails {
            name: row.try_get(4)?,
            description: row.try_get(5)?,
            location: row.try_get(6)?,
            venue: row.try_get(7)?,
            has_profile_media: row.try_get(12)?,
            has_banner_media: row.try_get(13)?,
        },
        revision: row.try_get(11)?,
    })
}

fn lock_activity(tx: &Tx<'_>, activity: Uuid) -> Result<(), CommandError> {
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&format!("activities.activity:{activity}")],
    )?;
    Ok(())
}

/// Takes the per-Activity write lock, and for publication also reads the organizer's
/// approval (which locks it), before the permission guard takes its own shared locks.
/// One fixed order (Activity, approval, guard, rows) keeps two writers, or a writer and
/// an approval decision, from waiting on each other. Malformed ids are left to the
/// guard, which refuses them.
pub fn serialize(
    tx: &Tx<'_>,
    organizer: &str,
    activity: &str,
    publication: bool,
) -> Result<(), CommandError> {
    let (Ok(organizer_id), Ok(activity_id)) = (id(organizer), id(activity)) else {
        return Ok(());
    };
    lock_activity(tx, activity_id)?;
    if publication {
        verification(tx, &organizer_id.to_string())?;
    }
    Ok(())
}

fn tickets(tx: &Tx<'_>, activity: Uuid) -> Result<Vec<TicketType>, CommandError> {
    let sql = format!(
        "SELECT name, price_idr, quantity, {start}, {end}
         FROM ticketing.ticket_types WHERE activity_id = $1::text::uuid ORDER BY position",
        start = epoch("sale_start_at"),
        end = epoch("sale_end_at"),
    );
    tx.query(&sql, &[&activity.to_string()])?
        .iter()
        .map(|row| {
            Ok(TicketType {
                name: row.try_get(0)?,
                price_idr: row.try_get(1)?,
                quantity: row.try_get(2)?,
                sale_start: instant(row.try_get(3)?)?,
                sale_end: instant(row.try_get(4)?)?,
            })
        })
        .collect()
}

/// The organizer's current approval, or `None` when it has no application. The row
/// stays locked until the transaction ends, so a decision cannot land in between.
pub fn verification(tx: &Tx<'_>, organizer: &str) -> Result<Option<Verification>, CommandError> {
    approval(tx, organizer, true)
}

/// The same answer without the lock, for reads. A reader must not hold the Activity's
/// share lock and then wait on a decision that is about to update that Activity.
pub fn verification_snapshot(
    tx: &Tx<'_>,
    organizer: &str,
) -> Result<Option<Verification>, CommandError> {
    approval(tx, organizer, false)
}

fn approval(
    tx: &Tx<'_>,
    organizer: &str,
    lock: bool,
) -> Result<Option<Verification>, CommandError> {
    let organizer = id(organizer)?;
    let sql = format!(
        "SELECT status = 'approved' FROM organizers.applications
         WHERE organizer_id = $1::text::uuid {}",
        if lock { "FOR SHARE" } else { "" }
    );
    let row = tx.query_opt(&sql, &[&organizer.to_string()])?;
    row.map(|row| {
        Ok(Verification {
            organizer_id: organizer,
            approved: row.try_get(0)?,
        })
    })
    .transpose()
}

#[derive(Clone, Copy)]
enum Lock {
    None,
    Update,
}

fn load(
    tx: &Tx<'_>,
    organizer: Uuid,
    activity: Uuid,
    lock: Lock,
) -> Result<Option<Stored>, CommandError> {
    let lock = match lock {
        Lock::None => "",
        Lock::Update => "FOR UPDATE OF a",
    };
    let sql = format!(
        "SELECT {} FROM activities.activities a
         WHERE a.organizer_id = $1::text::uuid AND a.id = $2::text::uuid {lock}",
        columns()
    );
    let Some(row) = tx.query_opt(&sql, &[&organizer.to_string(), &activity.to_string()])? else {
        return Ok(None);
    };
    Ok(Some(Stored {
        record: record(&row)?,
        tickets: tickets(tx, activity)?,
    }))
}

/// One Activity of the organizer, with its ticket types. `None` for an unknown
/// Activity or one that belongs to another organizer.
pub fn get(tx: &Tx<'_>, organizer: &str, activity: &str) -> Result<Option<Stored>, CommandError> {
    load(tx, id(organizer)?, id(activity)?, Lock::None)
}

/// The organizer's Activities, newest first, without ticket types.
pub fn list(tx: &Tx<'_>, organizer: &str) -> Result<Vec<ActivityRecord>, CommandError> {
    let sql = format!(
        "SELECT {} FROM activities.activities a
         WHERE a.organizer_id = $1::text::uuid ORDER BY a.created_at DESC, a.id DESC",
        columns()
    );
    tx.query(&sql, &[&id(organizer)?.to_string()])?
        .iter()
        .map(record)
        .collect()
}

fn invalid(error: Invalid) -> Failure {
    Failure::Invalid(error)
}

/// Opens a private draft. The same key returns the same draft.
pub fn create_draft(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    key: &str,
    name: &str,
) -> Result<Created, Failure> {
    let organizer = id(organizer)?;
    if key.is_empty() || key != key.trim() || key.chars().count() > 100 {
        return Err(invalid(Invalid {
            field: "idempotencyKey",
            key: "error.activities.invalidRequest",
        }));
    }
    let name = DraftInput {
        name: name.to_owned(),
        description: String::new(),
        location: String::new(),
        venue: String::new(),
        schedule: None,
        tickets: Vec::new(),
    }
    .normalized()
    .map_err(invalid)?
    .name;
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&format!("activities.create:{organizer}:{key}")],
    )?;
    if let Some(row) = tx.query_opt(
        "SELECT activity_id::text FROM activities.create_operations
         WHERE organizer_id = $1::text::uuid AND idempotency_key = $2",
        &[&organizer.to_string(), &key],
    )? {
        return Ok(Created {
            activity_id: id(&row.try_get::<_, String>(0)?)?,
            replayed: true,
        });
    }
    // Drafts with different keys also wait for each other, so the cap holds.
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&format!("activities.cap:{organizer}")],
    )?;
    let existing: i64 = tx
        .query_one(
            "SELECT count(*) FROM activities.activities WHERE organizer_id = $1::text::uuid",
            &[&organizer.to_string()],
        )?
        .try_get(0)?;
    if existing >= MAX_ACTIVITIES_PER_ORGANIZER {
        return Err(CommandError::conflict("name", Message::new("error.activities.limit")).into());
    }
    actor.set_context(tx, "activity_draft_create")?;
    let created: String = tx
        .query_one(
            "INSERT INTO activities.activities (organizer_id, name, created_by)
             VALUES ($1::text::uuid, $2, $3) RETURNING id::text",
            &[&organizer.to_string(), &name, &actor.user_id],
        )?
        .try_get(0)?;
    tx.execute(
        "INSERT INTO activities.create_operations (organizer_id, idempotency_key, activity_id, created_by)
         VALUES ($1::text::uuid, $2, $3::text::uuid, $4)",
        &[&organizer.to_string(), &key, &created, &actor.user_id],
    )?;
    Ok(Created {
        activity_id: id(&created)?,
        replayed: false,
    })
}

/// Saves the whole editable state of a private draft, ticket types included. The
/// caller sends the revision it read; an older one is refused instead of overwriting.
pub fn save_draft(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    activity: &str,
    expected_revision: i64,
    input: DraftInput,
) -> Result<Stored, Failure> {
    let (organizer, activity) = (id(organizer)?, id(activity)?);
    let input = input.normalized().map_err(invalid)?;
    lock_activity(tx, activity)?;
    let current =
        load(tx, organizer, activity, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    if !current.record.activity.can_edit() {
        return Err(Failure::Refused(Refusal::NotDraft));
    }
    if current.record.revision != expected_revision {
        return Err(Failure::Stale);
    }
    actor.set_context(tx, "activity_draft_save")?;
    let (start, end, zone) = match &input.schedule {
        Some(schedule) => (
            Some(micros(schedule.start_instant())),
            schedule.end_instant().map(micros),
            Some(schedule.zone_name().to_owned()),
        ),
        None => (None, None, None),
    };
    tx.execute(
        "UPDATE activities.activities
         SET name = $3, description = $4, location = $5, venue = $6,
             scheduled_start_at = CASE WHEN $7::bigint IS NULL THEN NULL
                 ELSE timestamptz 'epoch' + $7::bigint * interval '1 microsecond' END,
             scheduled_end_at = CASE WHEN $8::bigint IS NULL THEN NULL
                 ELSE timestamptz 'epoch' + $8::bigint * interval '1 microsecond' END,
             time_zone = $9, revision = revision + 1
         WHERE organizer_id = $1::text::uuid AND id = $2::text::uuid
           AND status = 'DRAFT' AND visibility = 'PRIVATE'",
        &[
            &organizer.to_string(),
            &activity.to_string(),
            &input.name,
            &input.description,
            &input.location,
            &input.venue,
            &start,
            &end,
            &zone,
        ],
    )?;
    tx.execute(
        "DELETE FROM ticketing.ticket_types WHERE organizer_id = $1::text::uuid AND activity_id = $2::text::uuid",
        &[&organizer.to_string(), &activity.to_string()],
    )?;
    for (index, ticket) in input.tickets.iter().enumerate() {
        let position = i16::try_from(index + 1).map_err(|_| CommandError::forbidden())?;
        tx.execute(
            "INSERT INTO ticketing.ticket_types
                 (organizer_id, activity_id, position, name, price_idr, quantity, sale_start_at, sale_end_at)
             VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, $6,
                     timestamptz 'epoch' + $7::bigint * interval '1 microsecond',
                     timestamptz 'epoch' + $8::bigint * interval '1 microsecond')",
            &[
                &organizer.to_string(),
                &activity.to_string(),
                &position,
                &ticket.name,
                &ticket.price_idr,
                &ticket.quantity,
                &micros(ticket.sale_start),
                &micros(ticket.sale_end),
            ],
        )?;
    }
    Ok(load(tx, organizer, activity, Lock::None)?.ok_or_else(CommandError::forbidden)?)
}

/// Publishes the private draft at `expected_revision` after re-reading the organizer's
/// approval in this transaction. `visibility` chooses whether it is also listed in Main.
pub fn publish(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    activity: &str,
    expected_revision: i64,
    visibility: Visibility,
) -> Result<Stored, Failure> {
    let (organizer_id, activity_id) = (id(organizer)?, id(activity)?);
    lock_activity(tx, activity_id)?;
    let approval = verification(tx, organizer)?;
    let current =
        load(tx, organizer_id, activity_id, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    current
        .record
        .activity
        .check_publish(&current.record.details, approval)
        .map_err(Failure::Refused)?;
    // The caller publishes the draft it read, not a later one saved by someone else.
    if current.record.revision != expected_revision {
        return Err(Failure::Stale);
    }
    actor.set_context(tx, "activity_publish")?;
    tx.execute(
        "UPDATE activities.activities
         SET status = 'PUBLISHED', visibility = $3, published_at = clock_timestamp(),
             published_by = $4, revision = revision + 1
         WHERE organizer_id = $1::text::uuid AND id = $2::text::uuid
           AND status = 'DRAFT' AND visibility = 'PRIVATE'",
        &[
            &organizer_id.to_string(),
            &activity_id.to_string(),
            &visibility.as_str(),
            &actor.user_id,
        ],
    )?;
    Ok(load(tx, organizer_id, activity_id, Lock::None)?.ok_or_else(CommandError::forbidden)?)
}

/// Lists or unlists a published Activity. Needs the current approval like publication.
pub fn set_visibility(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    activity: &str,
    visibility: Visibility,
) -> Result<Stored, Failure> {
    let (organizer_id, activity_id) = (id(organizer)?, id(activity)?);
    lock_activity(tx, activity_id)?;
    let approval = verification(tx, organizer)?;
    let current =
        load(tx, organizer_id, activity_id, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    current
        .record
        .activity
        .check_visibility(approval)
        .map_err(Failure::Refused)?;
    actor.set_context(tx, "activity_visibility")?;
    if current.record.activity.visibility != visibility {
        tx.execute(
            "UPDATE activities.activities SET visibility = $3, revision = revision + 1
             WHERE organizer_id = $1::text::uuid AND id = $2::text::uuid AND status = 'PUBLISHED'",
            &[
                &organizer_id.to_string(),
                &activity_id.to_string(),
                &visibility.as_str(),
            ],
        )?;
    }
    Ok(load(tx, organizer_id, activity_id, Lock::None)?.ok_or_else(CommandError::forbidden)?)
}

/// Accepts PNG, JPEG and WebP by their leading bytes, never by the declared type alone.
pub fn sniff_media(declared: &str, bytes: &[u8]) -> Option<&'static str> {
    let detected = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return None;
    };
    (declared.trim().eq_ignore_ascii_case(detected)).then_some(detected)
}

/// Stores the profile photo or banner of a private draft.
pub fn put_media(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    activity: &str,
    kind: MediaKind,
    declared_type: &str,
    bytes: &[u8],
) -> Result<(), Failure> {
    let (organizer, activity) = (id(organizer)?, id(activity)?);
    if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
        return Err(Failure::UnsupportedMedia);
    }
    let media_type = sniff_media(declared_type, bytes).ok_or(Failure::UnsupportedMedia)?;
    lock_activity(tx, activity)?;
    let current =
        load(tx, organizer, activity, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    if !current.record.activity.can_edit() {
        return Err(Failure::Refused(Refusal::NotDraft));
    }
    actor.set_context(tx, "activity_media_put")?;
    tx.execute(
        "INSERT INTO activities.media (organizer_id, activity_id, kind, media_type, bytes, sha256, updated_by)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, sha256($5), $6)
         ON CONFLICT (activity_id, kind) DO UPDATE
         SET media_type = EXCLUDED.media_type, bytes = EXCLUDED.bytes, sha256 = EXCLUDED.sha256,
             updated_by = EXCLUDED.updated_by, updated_at = clock_timestamp()",
        &[
            &organizer.to_string(),
            &activity.to_string(),
            &kind.as_str(),
            &media_type,
            &bytes,
            &actor.user_id,
        ],
    )?;
    Ok(())
}

/// Removes the profile photo or banner of a private draft.
pub fn delete_media(
    tx: &Tx<'_>,
    actor: &Audit,
    organizer: &str,
    activity: &str,
    kind: MediaKind,
) -> Result<(), Failure> {
    let (organizer, activity) = (id(organizer)?, id(activity)?);
    lock_activity(tx, activity)?;
    let current =
        load(tx, organizer, activity, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    if !current.record.activity.can_edit() {
        return Err(Failure::Refused(Refusal::NotDraft));
    }
    actor.set_context(tx, "activity_media_delete")?;
    tx.execute(
        "DELETE FROM activities.media
         WHERE organizer_id = $1::text::uuid AND activity_id = $2::text::uuid AND kind = $3",
        &[
            &organizer.to_string(),
            &activity.to_string(),
            &kind.as_str(),
        ],
    )?;
    Ok(())
}

/// The stored image of an Activity the organizer manages (any state).
pub fn media(
    tx: &Tx<'_>,
    organizer: &str,
    activity: &str,
    kind: MediaKind,
) -> Result<Option<(String, Vec<u8>)>, CommandError> {
    let row = tx.query_opt(
        "SELECT media_type, bytes FROM activities.media
         WHERE organizer_id = $1::text::uuid AND activity_id = $2::text::uuid AND kind = $3",
        &[
            &id(organizer)?.to_string(),
            &id(activity)?.to_string(),
            &kind.as_str(),
        ],
    )?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .transpose()
}

/// An Activity that passed the sale gate. Only [`public`] constructs one, so holding
/// a value proves the gate ran against current approval and ticket data.
pub struct OnSale {
    record: ActivityRecord,
    tickets: Vec<TicketType>,
    verification: Verification,
    sale: SaleAvailability,
    now: Timestamp,
}

impl OnSale {
    /// The public fields, or `None` if the gate no longer holds at `now`.
    pub fn activity(&self) -> Option<PublicActivity<'_>> {
        self.record
            .public_projection(Some(self.verification), Some(&self.sale), self.now)
    }

    /// Ticket types whose sale has not ended.
    pub fn tickets(&self) -> impl Iterator<Item = (&TicketType, bool)> {
        self.tickets
            .iter()
            .filter(|ticket| ticket.sale_end > self.now)
            .map(|ticket| (ticket, ticket.on_sale(self.now)))
    }
}

/// Published, public Activities of approved organizers with a ticket on sale at
/// `now`, soonest first. The sale gate is part of the query, so the listing limit never
/// cuts off a sellable Activity in favour of one that is not. The domain gate is
/// checked again on every row. `only` narrows to one Activity for the detail URL. Anything
/// else (draft, private, unapproved, nothing on sale, unknown) is simply absent.
pub fn public(
    tx: &Tx<'_>,
    only: Option<&str>,
    now: Timestamp,
) -> Result<Vec<OnSale>, CommandError> {
    let only = match only {
        Some(text) => match Uuid::parse_str(text) {
            Ok(value) => Some(value.to_string()),
            Err(_) => return Ok(Vec::new()),
        },
        None => None,
    };
    let sql = format!(
        "SELECT {columns},
                coalesce(ap.status = 'approved', false),
                (SELECT {first} FROM ticketing.ticket_types t WHERE t.activity_id = a.id),
                (SELECT {last} FROM ticketing.ticket_types t WHERE t.activity_id = a.id),
                EXISTS (SELECT FROM ticketing.ticket_types t WHERE t.activity_id = a.id
                        AND t.sale_start_at <= clock.at AND clock.at < t.sale_end_at)
         FROM activities.activities a
         CROSS JOIN (SELECT timestamptz 'epoch' + $2::bigint * interval '1 microsecond' AS at) clock
         LEFT JOIN organizers.applications ap ON ap.organizer_id = a.organizer_id
         WHERE a.status = 'PUBLISHED' AND a.visibility = 'PUBLIC'
           AND a.scheduled_start_at IS NOT NULL
           AND ap.status = 'approved'
           AND EXISTS (SELECT FROM ticketing.ticket_types t WHERE t.activity_id = a.id
                       AND t.sale_start_at <= clock.at AND clock.at < t.sale_end_at)
           AND ($1::text IS NULL OR a.id = $1::text::uuid)
         ORDER BY a.scheduled_start_at, a.id
         LIMIT {MAX_PUBLIC_LISTING}",
        columns = columns(),
        first = epoch("min(t.sale_start_at)"),
        last = epoch("max(t.sale_end_at)"),
    );
    let mut on_sale = Vec::new();
    for row in tx.query(&sql, &[&only, &micros(now)])? {
        let record = record(&row)?;
        let approved: bool = row.try_get(14)?;
        let first: Option<i64> = row.try_get(15)?;
        let last: Option<i64> = row.try_get(16)?;
        let available: bool = row.try_get(17)?;
        let Some((first, last)) = first.zip(last) else {
            continue;
        };
        let scope = record.activity.scope;
        let verification = Verification {
            organizer_id: scope.organizer_id,
            approved,
        };
        let sale = SaleAvailability {
            scope,
            window: instant(first)?..instant(last)?,
            has_available_tickets: available,
        };
        if record
            .public_projection(Some(verification), Some(&sale), now)
            .is_none()
        {
            continue;
        }
        let tickets = tickets(tx, scope.activity_id)?;
        on_sale.push(OnSale {
            record,
            tickets,
            verification,
            sale,
            now,
        });
    }
    Ok(on_sale)
}

/// The stored image of an Activity that is on sale. Anything else is absent.
pub fn public_media(
    tx: &Tx<'_>,
    activity: &str,
    kind: MediaKind,
    now: Timestamp,
) -> Result<Option<(String, Vec<u8>)>, CommandError> {
    let Some(found) = public(tx, Some(activity), now)?.into_iter().next() else {
        return Ok(None);
    };
    let scope = found.record.activity.scope;
    media(
        tx,
        &scope.organizer_id.to_string(),
        &scope.activity_id.to_string(),
        kind,
    )
}
