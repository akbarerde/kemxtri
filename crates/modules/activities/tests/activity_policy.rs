use jiff::{Timestamp, civil::date};
use kemxtri_activities::{
    Activity, ActivityDetails, ActivityPermission, ActivityRecord, ActivityScope, ActivityStatus,
    Grant, Membership, OrganizerAccess, SaleAvailability, Schedule, ScheduleError, Verification,
    Visibility,
};
use uuid::Uuid;

const APPROVED: Uuid = Uuid::from_u128(1);
const UNDER_REVIEW: Uuid = Uuid::from_u128(2);
const APPROVED_ACTIVITY: Uuid = Uuid::from_u128(3);
const DRAFT_ACTIVITY: Uuid = Uuid::from_u128(4);
const APPROVED_DECISION: Verification = Verification {
    organizer_id: APPROVED,
    approved: true,
};
const UNDER_REVIEW_DECISION: Verification = Verification {
    organizer_id: UNDER_REVIEW,
    approved: false,
};

const OWNER_GRANTS: [Grant; 5] = [
    organizer_grant(ActivityPermission::Read),
    organizer_grant(ActivityPermission::Create),
    organizer_grant(ActivityPermission::EditDraft),
    organizer_grant(ActivityPermission::Publish),
    organizer_grant(ActivityPermission::PayWristbands),
];

const fn organizer_grant(permission: ActivityPermission) -> Grant {
    Grant {
        permission,
        activity_id: None,
    }
}

fn owner_membership(organizer_id: Uuid) -> Membership<'static> {
    Membership {
        organizer_id,
        grants: &OWNER_GRANTS,
    }
}

fn owner_access(organizer_id: Uuid) -> OrganizerAccess<'static> {
    OrganizerAccess::new(organizer_id, owner_membership(organizer_id)).unwrap()
}

fn private_draft() -> Activity {
    Activity {
        scope: ActivityScope {
            organizer_id: UNDER_REVIEW,
            activity_id: DRAFT_ACTIVITY,
        },
        status: ActivityStatus::Draft,
        visibility: Visibility::Private,
        schedule: None,
    }
}

fn published() -> Activity {
    Activity {
        scope: ActivityScope {
            organizer_id: APPROVED,
            activity_id: APPROVED_ACTIVITY,
        },
        status: ActivityStatus::Published,
        visibility: Visibility::Public,
        schedule: Some(
            Schedule::from_local(date(2027, 1, 2).at(19, 0, 0, 0), None, "Asia/Jakarta").unwrap(),
        ),
    }
}

fn sale(scope: ActivityScope) -> SaleAvailability {
    SaleAvailability {
        scope,
        window: instant("2026-12-01T00:00:00Z")..instant("2027-01-02T12:00:00Z"),
        has_available_tickets: true,
    }
}

fn instant(value: &str) -> Timestamp {
    value.parse().unwrap()
}

#[test]
fn switching_organizers_rechecks_membership_and_approval() {
    // One synthetic user owns both organizers.
    let personal_owner = owner_access(APPROVED);
    let organization_owner = owner_access(UNDER_REVIEW);
    let mut personal_draft = published();
    personal_draft.status = ActivityStatus::Draft;
    personal_draft.visibility = Visibility::Private;
    let organization_draft = private_draft();

    assert!(personal_draft.can_publish(&personal_owner, Some(APPROVED_DECISION)));
    assert!(personal_draft.can_pay_wristbands(&personal_owner, Some(APPROVED_DECISION)));
    assert!(OrganizerAccess::new(UNDER_REVIEW, owner_membership(APPROVED)).is_none());
    assert!(!personal_draft.can_read_in_organizer(&organization_owner));
    assert!(!personal_draft.can_publish(&organization_owner, Some(APPROVED_DECISION)));
    assert!(!personal_draft.can_pay_wristbands(&organization_owner, Some(APPROVED_DECISION)));
    assert!(!organization_draft.can_read_in_organizer(&personal_owner));
    assert!(organization_owner.can_create_draft());
    assert!(organization_draft.can_read_in_organizer(&organization_owner));
    assert!(organization_draft.can_edit_draft(&organization_owner));

    for verification in [Some(UNDER_REVIEW_DECISION), Some(APPROVED_DECISION), None] {
        assert!(!organization_draft.can_publish(&organization_owner, verification));
        assert!(!organization_draft.can_pay_wristbands(&organization_owner, verification));
    }
}

#[test]
fn a_private_draft_requires_grants_for_that_activity() {
    let activity = private_draft();
    let grants = [
        Grant {
            permission: ActivityPermission::Read,
            activity_id: Some(DRAFT_ACTIVITY),
        },
        Grant {
            permission: ActivityPermission::EditDraft,
            activity_id: Some(APPROVED_ACTIVITY),
        },
        Grant {
            permission: ActivityPermission::Create,
            activity_id: Some(DRAFT_ACTIVITY),
        },
    ];
    let member = |grants| {
        OrganizerAccess::new(
            UNDER_REVIEW,
            Membership {
                organizer_id: UNDER_REVIEW,
                grants,
            },
        )
        .unwrap()
    };

    assert!(activity.can_read_in_organizer(&member(&grants)));
    assert!(!activity.can_edit_draft(&member(&grants)));
    assert!(!member(&grants).can_create_draft());
    assert!(!activity.can_read_in_organizer(&member(&[])));

    let other_activity = Activity {
        scope: ActivityScope {
            activity_id: APPROVED_ACTIVITY,
            ..activity.scope
        },
        ..private_draft()
    };
    assert!(!other_activity.can_read_in_organizer(&member(&grants)));
    assert!(other_activity.can_edit_draft(&member(&grants)));
}

#[test]
fn approval_does_not_grant_publication_or_wristband_payment_permissions() {
    let mut activity = published();
    activity.status = ActivityStatus::Draft;
    activity.visibility = Visibility::Private;
    let grants = [organizer_grant(ActivityPermission::Read)];
    let access = OrganizerAccess::new(
        APPROVED,
        Membership {
            organizer_id: APPROVED,
            grants: &grants,
        },
    )
    .unwrap();

    assert!(activity.can_read_in_organizer(&access));
    assert!(!activity.can_edit_draft(&access));
    assert!(!activity.can_publish(&access, Some(APPROVED_DECISION)));
    assert!(!activity.can_pay_wristbands(&access, Some(APPROVED_DECISION)));
}

#[test]
fn draft_projection_returns_details_only_to_the_authorized_organizer() {
    let mut record = ActivityRecord {
        activity: private_draft(),
        details: ActivityDetails {
            name: "Private fixture".into(),
            description: String::new(),
            location: String::new(),
            venue: String::new(),
            profile_media_id: Some(Uuid::from_u128(5)),
            banner_media_id: None,
        },
        revision: 1,
    };
    let owner = owner_access(UNDER_REVIEW);

    assert!(record.draft_projection(&owner_access(APPROVED)).is_none());
    let draft = record.draft_projection(&owner).unwrap();
    assert_eq!(draft.details.name, "Private fixture");
    assert_eq!(draft.details.profile_media_id, Some(Uuid::from_u128(5)));
    assert_eq!(draft.revision, 1);

    record.activity.visibility = Visibility::Public;
    assert!(record.draft_projection(&owner).is_none());
    assert!(!record.activity.can_edit_draft(&owner));
}

#[test]
fn main_requires_a_published_public_activity_with_a_schedule() {
    let mut activity = published();
    let sale = sale(activity.scope);
    let now = sale.window.start;
    let verification = Some(APPROVED_DECISION);

    assert!(activity.is_on_sale(verification, Some(&sale), now));
    for status in [
        ActivityStatus::Draft,
        ActivityStatus::Completed,
        ActivityStatus::Archived,
        ActivityStatus::Cancelled,
    ] {
        activity.status = status;
        assert!(!activity.is_on_sale(verification, Some(&sale), now));
    }
    activity.status = ActivityStatus::Published;
    activity.visibility = Visibility::Private;
    assert!(!activity.is_on_sale(verification, Some(&sale), now));
    activity.visibility = Visibility::Public;
    activity.schedule = None;
    assert!(!activity.is_on_sale(verification, Some(&sale), now));
}

#[test]
fn main_requires_current_approval_and_sale_data_for_the_same_activity() {
    let activity = published();
    let mut sale = sale(activity.scope);
    let now = sale.window.start;
    let verification = Some(APPROVED_DECISION);

    assert!(!activity.is_on_sale(None, Some(&sale), now));
    assert!(!activity.is_on_sale(Some(UNDER_REVIEW_DECISION), Some(&sale), now));
    let revoked = Verification {
        approved: false,
        ..APPROVED_DECISION
    };
    assert!(!activity.is_on_sale(Some(revoked), Some(&sale), now));
    assert!(!activity.is_on_sale(verification, None, now));
    sale.scope.activity_id = DRAFT_ACTIVITY;
    assert!(!activity.is_on_sale(verification, Some(&sale), now));
    sale.scope = ActivityScope {
        organizer_id: UNDER_REVIEW,
        ..activity.scope
    };
    assert!(!activity.is_on_sale(verification, Some(&sale), now));
    sale.scope = activity.scope;
    sale.has_available_tickets = false;
    assert!(!activity.is_on_sale(verification, Some(&sale), now));
}

#[test]
fn main_includes_the_sale_start_and_excludes_the_sale_end() {
    let activity = published();
    let sale = sale(activity.scope);
    let on_sale = |now| activity.is_on_sale(Some(APPROVED_DECISION), Some(&sale), now);

    assert!(!on_sale(instant("2026-11-30T23:59:59Z")));
    assert!(on_sale(sale.window.start));
    assert!(on_sale(instant("2027-01-02T18:59:59+07:00")));
    assert!(!on_sale(sale.window.end));
}

#[test]
fn schedule_round_trips_utc_and_the_activity_zone_across_midnight() {
    let start = date(2027, 1, 2).at(0, 30, 0, 0);
    let end = date(2027, 1, 2).at(2, 0, 0, 0);
    let schedule = Schedule::from_local(start, Some(end), "Asia/Jakarta").unwrap();
    let start_utc = instant("2027-01-01T17:30:00Z");
    let end_utc = instant("2027-01-01T19:00:00Z");
    assert_eq!(schedule.start().timestamp(), start_utc);
    assert_eq!(schedule.end().unwrap().timestamp(), end_utc);

    let restored = Schedule::from_instants(start_utc, Some(end_utc), "Asia/Jakarta").unwrap();
    assert_eq!(restored.start().datetime(), start);
    assert_eq!(restored.end().unwrap().datetime(), end);
    assert_eq!(
        restored.start().time_zone().iana_name(),
        Some("Asia/Jakarta")
    );
}

#[test]
fn schedule_rejects_invalid_zones_reversed_dates_and_ambiguous_wall_time() {
    let start = date(2027, 1, 2).at(19, 0, 0, 0);
    let earlier = date(2027, 1, 2).at(18, 0, 0, 0);
    for invalid_zone in ["Asia/Unknown", "Etc/Unknown"] {
        assert!(matches!(
            Schedule::from_local(start, None, invalid_zone),
            Err(ScheduleError::InvalidTimeZone)
        ));
    }
    assert!(matches!(
        Schedule::from_local(start, Some(earlier), "Asia/Jakarta"),
        Err(ScheduleError::EndBeforeStart)
    ));

    for ambiguous in [
        date(2027, 3, 14).at(2, 30, 0, 0),
        date(2027, 11, 7).at(1, 30, 0, 0),
    ] {
        assert!(matches!(
            Schedule::from_local(ambiguous, None, "America/New_York"),
            Err(ScheduleError::InvalidLocalTime)
        ));
    }
}
