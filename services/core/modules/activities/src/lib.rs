//! Activity drafts, publication, visibility and the schedule (F02-05).
//!
//! The rules here are pure. The store runs them inside the caller's transaction
//! after the caller has checked the tenant grant, and resolves the organizer's
//! approval and the ticket sale from their authoritative rows for every request.

mod schedule;
pub mod store;

use std::ops::Range;

pub use jiff::Timestamp;
pub use schedule::{Schedule, ScheduleError, parse_instant};
use uuid::Uuid;

pub const MODULE: &str = "activities";
pub const SCHEMA: &str = "activities";
/// Activity metadata, media, ticket-type drafts and the owner grants.
pub const MIGRATION: &str = include_str!("schema.sql");

/// Tenant grants this module's routes require. The guard checks them with the exact
/// organizer or Activity scope before any statement in [`store`] runs.
pub mod permission {
    pub const READ: &str = "activities.read";
    pub const CREATE: &str = "activities.create";
    pub const EDIT: &str = "activities.edit";
    pub const PUBLISH: &str = "activities.publish";
    /// Prepare wristband designs for an Activity (owned by the design store).
    pub const DESIGN: &str = "wristbands.orders.create";

    /// What the creating owner holds while the application is still a draft. Publishing
    /// is not here: it follows approval.
    pub const OWNER_DRAFT: [&str; 4] = [READ, CREATE, EDIT, DESIGN];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivityScope {
    pub organizer_id: Uuid,
    pub activity_id: Uuid,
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
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Published => "PUBLISHED",
            Self::Completed => "COMPLETED",
            Self::Archived => "ARCHIVED",
            Self::Cancelled => "CANCELLED",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "DRAFT" => Self::Draft,
            "PUBLISHED" => Self::Published,
            "COMPLETED" => Self::Completed,
            "ARCHIVED" => Self::Archived,
            "CANCELLED" => Self::Cancelled,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

impl Visibility {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Private => "PRIVATE",
            Self::Public => "PUBLIC",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "PRIVATE" => Some(Self::Private),
            "PUBLIC" => Some(Self::Public),
            _ => None,
        }
    }
}

/// Current verification of an organizer. Missing decisions are `None` at the call
/// site, which never counts as approved.
#[derive(Clone, Copy, Debug)]
pub struct Verification {
    pub organizer_id: Uuid,
    pub approved: bool,
}

/// Ticketing supplies the window and whether at least one ticket type can be sold now.
pub struct SaleAvailability {
    pub scope: ActivityScope,
    pub window: Range<Timestamp>,
    pub has_available_tickets: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityDetails {
    pub name: String,
    pub description: String,
    pub location: String,
    pub venue: String,
    pub has_profile_media: bool,
    pub has_banner_media: bool,
}

/// Why an Activity cannot be published or have its visibility changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Only a private draft publishes.
    NotDraft,
    /// Only a published Activity has a visibility to change.
    NotPublished,
    /// The organizer has no current approval.
    NotApproved,
    NameRequired,
    ScheduleRequired,
}

impl Refusal {
    pub const fn key(self) -> &'static str {
        match self {
            Self::NotDraft => "error.activities.notDraft",
            Self::NotPublished => "error.activities.notPublished",
            Self::NotApproved => "error.activities.approvalRequired",
            Self::NameRequired => "error.activities.nameRequired",
            Self::ScheduleRequired => "error.activities.scheduleRequired",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub scope: ActivityScope,
    pub status: ActivityStatus,
    pub visibility: Visibility,
    pub schedule: Option<Schedule>,
}

impl Activity {
    /// Draft edits include ticket types, prices and the schedule. Wristband designs
    /// are prepared through their own store with the organizer's design grant.
    pub fn can_edit(&self) -> bool {
        self.is_private_draft()
    }

    /// Publication needs a named Activity with a start and zone, and the organizer's
    /// current approval. The grant is checked separately by the caller.
    pub fn check_publish(
        &self,
        details: &ActivityDetails,
        verification: Option<Verification>,
    ) -> Result<(), Refusal> {
        if !self.is_private_draft() {
            return Err(Refusal::NotDraft);
        }
        if !self.is_approved(verification) {
            return Err(Refusal::NotApproved);
        }
        if details.name.trim().is_empty() {
            return Err(Refusal::NameRequired);
        }
        if self.schedule.is_none() {
            return Err(Refusal::ScheduleRequired);
        }
        Ok(())
    }

    /// Listing or unlisting a published Activity also needs the current approval.
    pub fn check_visibility(&self, verification: Option<Verification>) -> Result<(), Refusal> {
        if self.status != ActivityStatus::Published {
            return Err(Refusal::NotPublished);
        }
        if !self.is_approved(verification) {
            return Err(Refusal::NotApproved);
        }
        Ok(())
    }

    /// Paying for a wristband order needs the organizer's current approval, whatever
    /// the state of the Activity.
    pub fn can_pay_wristbands(&self, verification: Option<Verification>) -> bool {
        self.is_approved(verification)
    }

    /// The marketplace listing and the public detail URL use this one gate.
    pub fn is_on_sale(
        &self,
        verification: Option<Verification>,
        sale: Option<&SaleAvailability>,
        now: Timestamp,
    ) -> bool {
        self.status == ActivityStatus::Published
            && self.visibility == Visibility::Public
            && self.schedule.is_some()
            && self.is_approved(verification)
            && sale.is_some_and(|sale| {
                sale.scope == self.scope && sale.has_available_tickets && sale.window.contains(&now)
            })
    }

    fn is_private_draft(&self) -> bool {
        self.status == ActivityStatus::Draft && self.visibility == Visibility::Private
    }

    fn is_approved(&self, verification: Option<Verification>) -> bool {
        verification.is_some_and(|decision| {
            decision.organizer_id == self.scope.organizer_id && decision.approved
        })
    }
}

#[derive(Clone, Debug)]
pub struct ActivityRecord {
    pub activity: Activity,
    pub details: ActivityDetails,
    pub revision: i64,
}

/// A ticket type prepared on a draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketType {
    pub name: String,
    pub price_idr: i64,
    pub quantity: i32,
    pub sale_start: Timestamp,
    pub sale_end: Timestamp,
}

impl TicketType {
    pub fn on_sale(&self, now: Timestamp) -> bool {
        (self.sale_start..self.sale_end).contains(&now)
    }
}

impl ActivityRecord {
    /// Resolve verification and sale availability in Core before building a response.
    pub fn public_projection(
        &self,
        verification: Option<Verification>,
        sale: Option<&SaleAvailability>,
        now: Timestamp,
    ) -> Option<PublicActivity<'_>> {
        if !self.activity.is_on_sale(verification, sale, now) {
            return None;
        }
        Some(PublicActivity {
            id: self.activity.scope.activity_id,
            name: &self.details.name,
            description: &self.details.description,
            location: &self.details.location,
            venue: &self.details.venue,
            schedule: self.activity.schedule.as_ref()?,
            has_profile_media: self.details.has_profile_media,
            has_banner_media: self.details.has_banner_media,
        })
    }
}

/// Public response fields. The organizer, revision and storage references stay internal.
#[non_exhaustive]
pub struct PublicActivity<'a> {
    pub id: Uuid,
    pub name: &'a str,
    pub description: &'a str,
    pub location: &'a str,
    pub venue: &'a str,
    pub schedule: &'a Schedule,
    pub has_profile_media: bool,
    pub has_banner_media: bool,
}

/// What an organizer sends when saving a draft: the whole editable state.
#[derive(Clone, Debug)]
pub struct DraftInput {
    pub name: String,
    pub description: String,
    pub location: String,
    pub venue: String,
    pub schedule: Option<Schedule>,
    pub tickets: Vec<TicketType>,
}

/// An input rule the draft breaks: the field and the message key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub field: &'static str,
    pub key: &'static str,
}

pub const MAX_TICKET_TYPES: usize = 20;

impl DraftInput {
    /// Text is trimmed and measured in characters. Control characters are refused,
    /// except line breaks in the description.
    pub fn normalized(mut self) -> Result<Self, Invalid> {
        fn text(
            value: &mut String,
            max: usize,
            field: &'static str,
            multiline: bool,
        ) -> Result<(), Invalid> {
            let trimmed = value.trim();
            let clean = trimmed
                .chars()
                .all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\r' | '\t')));
            if !clean || trimmed.chars().count() > max {
                return Err(Invalid {
                    field,
                    key: "error.activities.invalidText",
                });
            }
            *value = trimmed.to_owned();
            Ok(())
        }
        text(&mut self.name, 120, "name", false)?;
        text(&mut self.description, 4000, "description", true)?;
        text(&mut self.location, 240, "location", false)?;
        text(&mut self.venue, 240, "venue", false)?;
        if self.tickets.len() > MAX_TICKET_TYPES {
            return Err(Invalid {
                field: "tickets",
                key: "error.activities.tooManyTickets",
            });
        }
        for ticket in &mut self.tickets {
            text(&mut ticket.name, 80, "tickets", false)?;
            if ticket.name.is_empty()
                || !(0..=100_000_000).contains(&ticket.price_idr)
                || !(1..=1_000_000).contains(&ticket.quantity)
                || ticket.sale_end <= ticket.sale_start
            {
                return Err(Invalid {
                    field: "tickets",
                    key: "error.activities.invalidTicket",
                });
            }
        }
        Ok(self)
    }
}
