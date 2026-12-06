use jiff::Timestamp;
use uuid::Uuid;

use crate::{Activity, OrganizerAccess, SaleAvailability, Schedule, Verification};

pub struct ActivityDetails {
    pub name: String,
    pub description: String,
    pub location: String,
    pub venue: String,
    pub profile_media_id: Option<Uuid>,
    pub banner_media_id: Option<Uuid>,
}

pub struct ActivityRecord {
    pub activity: Activity,
    pub details: ActivityDetails,
    pub revision: i64,
}

impl ActivityRecord {
    pub fn draft_projection(&self, access: &OrganizerAccess<'_>) -> Option<&Self> {
        (self.activity.is_private_draft() && self.activity.can_read_in_organizer(access))
            .then_some(self)
    }

    /// Resolve verification and sale availability in Core before constructing the HTTP response.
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
        })
    }
}

/// Public response fields. Media links require separate authorization to release the assets.
#[non_exhaustive]
pub struct PublicActivity<'a> {
    pub id: Uuid,
    pub name: &'a str,
    pub description: &'a str,
    pub location: &'a str,
    pub venue: &'a str,
    pub schedule: &'a Schedule,
}
