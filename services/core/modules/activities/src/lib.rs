//! Activity data and policy for Core. Adapters resolve active membership, verification
//! and sale availability from their authoritative stores for each request.

mod details;
pub mod postgres;
mod schedule;

use std::ops::Range;

pub use details::{ActivityDetails, ActivityRecord, PublicActivity};
use jiff::Timestamp;
pub use schedule::{Schedule, ScheduleError};
use uuid::Uuid;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityPermission {
    Read,
    Create,
    EditDraft,
    Publish,
    PayWristbands,
}

#[derive(Clone, Copy, Debug)]
pub struct Grant {
    pub permission: ActivityPermission,
    /// `None` grants organizer-wide access. An assignment grants access to one Activity.
    pub activity_id: Option<Uuid>,
}

/// Effective grants of the active membership for the authenticated user.
pub struct Membership<'a> {
    pub organizer_id: Uuid,
    pub grants: &'a [Grant],
}

pub struct OrganizerAccess<'a> {
    membership: Membership<'a>,
}

impl<'a> OrganizerAccess<'a> {
    pub fn new(selected_organizer_id: Uuid, membership: Membership<'a>) -> Option<Self> {
        (membership.organizer_id == selected_organizer_id).then_some(Self { membership })
    }

    pub fn can_create_draft(&self) -> bool {
        self.allows(ActivityPermission::Create, None)
    }

    fn allows(&self, permission: ActivityPermission, activity_id: Option<Uuid>) -> bool {
        self.membership.grants.iter().any(|grant| {
            grant.permission == permission
                && (grant.activity_id.is_none() || grant.activity_id == activity_id)
        })
    }
}

/// Current verification of an organizer. Missing decisions are represented by `None`.
#[derive(Clone, Copy, Debug)]
pub struct Verification {
    pub organizer_id: Uuid,
    pub approved: bool,
}

/// Ticketing supplies the window and whether at least one ticket type can be sold.
pub struct SaleAvailability {
    pub scope: ActivityScope,
    pub window: Range<Timestamp>,
    pub has_available_tickets: bool,
}

pub struct Activity {
    pub scope: ActivityScope,
    pub status: ActivityStatus,
    pub visibility: Visibility,
    pub schedule: Option<Schedule>,
}

impl Activity {
    pub fn can_read_in_organizer(&self, access: &OrganizerAccess<'_>) -> bool {
        self.allows(access, ActivityPermission::Read)
    }

    /// Draft edits include ticket types, prices and wristband designs.
    pub fn can_edit_draft(&self, access: &OrganizerAccess<'_>) -> bool {
        self.is_private_draft() && self.allows(access, ActivityPermission::EditDraft)
    }

    pub fn can_publish(
        &self,
        access: &OrganizerAccess<'_>,
        verification: Option<Verification>,
    ) -> bool {
        self.is_private_draft()
            && self.allows(access, ActivityPermission::Publish)
            && self.is_approved(verification)
    }

    pub fn can_pay_wristbands(
        &self,
        access: &OrganizerAccess<'_>,
        verification: Option<Verification>,
    ) -> bool {
        self.allows(access, ActivityPermission::PayWristbands) && self.is_approved(verification)
    }

    /// Use the same gate for the marketplace listing and the public detail URL.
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

    fn allows(&self, access: &OrganizerAccess<'_>, permission: ActivityPermission) -> bool {
        access.membership.organizer_id == self.scope.organizer_id
            && access.allows(permission, Some(self.scope.activity_id))
    }

    fn is_approved(&self, verification: Option<Verification>) -> bool {
        verification.is_some_and(|decision| {
            decision.organizer_id == self.scope.organizer_id && decision.approved
        })
    }
}
