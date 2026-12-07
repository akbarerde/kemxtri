//! Domain rules for Activity publication, visibility, the sale gate and the schedule.
//! All identifiers and times are synthetic.

use jiff::{Timestamp, civil::date};
use kemxtri_activities::{
    Activity, ActivityDetails, ActivityScope, ActivityStatus, DraftInput, Refusal,
    SaleAvailability, Schedule, ScheduleError, TicketType, Verification, Visibility, permission,
    store::sniff_media,
};
use uuid::Uuid;

const ALPHA: Uuid = Uuid::from_u128(1);
const BETA: Uuid = Uuid::from_u128(2);
const ALPHA_ACTIVITY: Uuid = Uuid::from_u128(3);
const BETA_ACTIVITY: Uuid = Uuid::from_u128(4);

fn instant(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn approved(organizer_id: Uuid) -> Option<Verification> {
    Some(Verification {
        organizer_id,
        approved: true,
    })
}

fn waiting(organizer_id: Uuid) -> Option<Verification> {
    Some(Verification {
        organizer_id,
        approved: false,
    })
}

fn schedule() -> Schedule {
    Schedule::parse("2027-01-02T19:00", None, "Asia/Jakarta").unwrap()
}

fn activity(
    organizer_id: Uuid,
    activity_id: Uuid,
    status: ActivityStatus,
    visibility: Visibility,
    schedule: Option<Schedule>,
) -> Activity {
    Activity {
        scope: ActivityScope {
            organizer_id,
            activity_id,
        },
        status,
        visibility,
        schedule,
    }
}

fn draft(organizer_id: Uuid, activity_id: Uuid) -> Activity {
    activity(
        organizer_id,
        activity_id,
        ActivityStatus::Draft,
        Visibility::Private,
        Some(schedule()),
    )
}

fn details(name: &str) -> ActivityDetails {
    ActivityDetails {
        name: name.into(),
        description: String::new(),
        location: String::new(),
        venue: String::new(),
        has_profile_media: false,
        has_banner_media: false,
    }
}

fn published(organizer_id: Uuid, activity_id: Uuid) -> Activity {
    activity(
        organizer_id,
        activity_id,
        ActivityStatus::Published,
        Visibility::Public,
        Some(schedule()),
    )
}

fn sale(scope: ActivityScope, open: &str, close: &str, tickets: bool) -> SaleAvailability {
    SaleAvailability {
        scope,
        window: instant(open)..instant(close),
        has_available_tickets: tickets,
    }
}

#[test]
fn a_draft_publishes_only_with_current_approval_a_name_and_a_schedule() {
    let draft = draft(ALPHA, ALPHA_ACTIVITY);
    let named = details("Fixture Festival");
    assert_eq!(draft.check_publish(&named, approved(ALPHA)), Ok(()));
    // Under review, no decision, a decision for another organizer, or one that was withdrawn.
    for verification in [waiting(ALPHA), None, approved(BETA), waiting(BETA)] {
        assert_eq!(
            draft.check_publish(&named, verification),
            Err(Refusal::NotApproved)
        );
    }
    assert_eq!(
        draft.check_publish(&details("  "), approved(ALPHA)),
        Err(Refusal::NameRequired)
    );
    let unscheduled = activity(
        ALPHA,
        ALPHA_ACTIVITY,
        ActivityStatus::Draft,
        Visibility::Private,
        None,
    );
    assert_eq!(
        unscheduled.check_publish(&named, approved(ALPHA)),
        Err(Refusal::ScheduleRequired)
    );
}

#[test]
fn only_a_private_draft_publishes_or_accepts_edits() {
    let named = details("Fixture Festival");
    for status in [
        ActivityStatus::Published,
        ActivityStatus::Completed,
        ActivityStatus::Archived,
        ActivityStatus::Cancelled,
    ] {
        let finished = activity(
            ALPHA,
            ALPHA_ACTIVITY,
            status,
            Visibility::Public,
            Some(schedule()),
        );
        assert!(!finished.can_edit(), "{status:?}");
        assert_eq!(
            finished.check_publish(&named, approved(ALPHA)),
            Err(Refusal::NotDraft)
        );
    }
    assert!(draft(ALPHA, ALPHA_ACTIVITY).can_edit());
}

#[test]
fn visibility_changes_need_a_published_activity_and_current_approval() {
    let live = published(ALPHA, ALPHA_ACTIVITY);
    assert_eq!(live.check_visibility(approved(ALPHA)), Ok(()));
    assert_eq!(
        live.check_visibility(waiting(ALPHA)),
        Err(Refusal::NotApproved)
    );
    assert_eq!(
        draft(ALPHA, ALPHA_ACTIVITY).check_visibility(approved(ALPHA)),
        Err(Refusal::NotPublished)
    );
}

#[test]
fn wristband_payment_follows_the_current_approval_not_the_draft_state() {
    let draft = draft(ALPHA, ALPHA_ACTIVITY);
    assert!(draft.can_pay_wristbands(approved(ALPHA)));
    assert!(!draft.can_pay_wristbands(waiting(ALPHA)));
    assert!(!draft.can_pay_wristbands(None));
    assert!(!draft.can_pay_wristbands(approved(BETA)));
}

#[test]
fn the_sale_gate_needs_every_condition_for_the_same_activity() {
    let live = published(ALPHA, ALPHA_ACTIVITY);
    let open = sale(
        live.scope,
        "2026-12-01T00:00:00Z",
        "2027-01-01T00:00:00Z",
        true,
    );
    let now = instant("2026-12-15T00:00:00Z");
    assert!(live.is_on_sale(approved(ALPHA), Some(&open), now));

    assert!(!live.is_on_sale(None, Some(&open), now));
    assert!(!live.is_on_sale(waiting(ALPHA), Some(&open), now));
    assert!(!live.is_on_sale(approved(BETA), Some(&open), now));
    assert!(!live.is_on_sale(approved(ALPHA), None, now));
    let no_tickets = sale(
        live.scope,
        "2026-12-01T00:00:00Z",
        "2027-01-01T00:00:00Z",
        false,
    );
    assert!(!live.is_on_sale(approved(ALPHA), Some(&no_tickets), now));
    // Sale data of another organizer's Activity or the same organizer's other Activity.
    for scope in [
        ActivityScope {
            organizer_id: BETA,
            activity_id: ALPHA_ACTIVITY,
        },
        ActivityScope {
            organizer_id: ALPHA,
            activity_id: BETA_ACTIVITY,
        },
    ] {
        let foreign = sale(scope, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z", true);
        assert!(!live.is_on_sale(approved(ALPHA), Some(&foreign), now));
    }
}

#[test]
fn the_sale_window_includes_its_start_and_excludes_its_end() {
    let live = published(ALPHA, ALPHA_ACTIVITY);
    let window = sale(
        live.scope,
        "2026-12-01T00:00:00Z",
        "2027-01-01T00:00:00Z",
        true,
    );
    let at = |text: &str| live.is_on_sale(approved(ALPHA), Some(&window), instant(text));
    assert!(!at("2026-11-30T23:59:59Z"));
    assert!(at("2026-12-01T00:00:00Z"));
    assert!(at("2026-12-31T23:59:59Z"));
    assert!(!at("2027-01-01T00:00:00Z"));
}

#[test]
fn drafts_private_listings_and_finished_activities_are_never_on_sale() {
    let now = instant("2026-12-15T00:00:00Z");
    let cases = [
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Draft,
            Visibility::Private,
            Some(schedule()),
        ),
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Published,
            Visibility::Private,
            Some(schedule()),
        ),
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Published,
            Visibility::Public,
            None,
        ),
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Cancelled,
            Visibility::Public,
            Some(schedule()),
        ),
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Completed,
            Visibility::Public,
            Some(schedule()),
        ),
        activity(
            ALPHA,
            ALPHA_ACTIVITY,
            ActivityStatus::Archived,
            Visibility::Public,
            Some(schedule()),
        ),
    ];
    for case in cases {
        let open = sale(
            case.scope,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            true,
        );
        assert!(
            !case.is_on_sale(approved(ALPHA), Some(&open), now),
            "{:?} {:?}",
            case.status,
            case.visibility
        );
    }
}

#[test]
fn switching_organizers_does_not_carry_approval_or_grants_over() {
    // The same account owns both organizers. Alpha is approved and Beta is under review:
    // the decision, not the account, is what the gate reads.
    let alpha = published(ALPHA, ALPHA_ACTIVITY);
    let beta = published(BETA, BETA_ACTIVITY);
    let window = |activity: &Activity| {
        sale(
            activity.scope,
            "2026-12-01T00:00:00Z",
            "2027-01-01T00:00:00Z",
            true,
        )
    };
    let now = instant("2026-12-15T00:00:00Z");
    assert!(alpha.is_on_sale(approved(ALPHA), Some(&window(&alpha)), now));
    assert!(!beta.is_on_sale(waiting(BETA), Some(&window(&beta)), now));
    assert!(!beta.is_on_sale(approved(ALPHA), Some(&window(&beta)), now));
    // The owner's draft grants are separate from publication, which follows approval.
    assert!(!permission::OWNER_DRAFT.contains(&permission::PUBLISH));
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
    assert_eq!(restored.zone_name(), "Asia/Jakarta");
}

#[test]
fn client_text_is_wall_time_in_the_zone_or_an_exact_instant() {
    let local =
        Schedule::parse("2027-01-02T00:30", Some("2027-01-02T02:00"), "Asia/Jakarta").unwrap();
    let exact = Schedule::parse(
        "2027-01-01T17:30:00Z",
        Some("2027-01-02T02:00:00+07:00"),
        "Asia/Jakarta",
    )
    .unwrap();
    assert_eq!(local, exact);
    assert_eq!(local.start_instant(), instant("2027-01-01T17:30:00Z"));
    assert_eq!(local.end_instant(), Some(instant("2027-01-01T19:00:00Z")));
}

#[test]
fn schedule_rejects_invalid_zones_reversed_dates_and_ambiguous_wall_time() {
    let start = date(2027, 1, 2).at(19, 0, 0, 0);
    let earlier = date(2027, 1, 2).at(18, 0, 0, 0);
    for invalid_zone in ["Asia/Unknown", "Etc/Unknown", "", "+07:00"] {
        assert!(matches!(
            Schedule::from_local(start, None, invalid_zone),
            Err(ScheduleError::InvalidTimeZone)
        ));
        assert!(matches!(
            Schedule::parse("2027-01-02T19:00", None, invalid_zone),
            Err(ScheduleError::InvalidTimeZone)
        ));
    }
    assert!(matches!(
        Schedule::from_local(start, Some(earlier), "Asia/Jakarta"),
        Err(ScheduleError::EndBeforeStart)
    ));
    assert!(matches!(
        Schedule::parse("2027-01-02T19:00", Some("2027-01-02T18:00"), "Asia/Jakarta"),
        Err(ScheduleError::EndBeforeStart)
    ));
    for garbage in ["", "tomorrow", "2027-13-40T00:00", "2027-01-02"] {
        assert!(matches!(
            Schedule::parse(garbage, None, "Asia/Jakarta"),
            Err(ScheduleError::InvalidLocalTime)
        ));
    }

    // An hour a DST change skips or repeats needs an exact instant.
    for ambiguous in ["2027-03-14T02:30", "2027-11-07T01:30"] {
        assert!(matches!(
            Schedule::parse(ambiguous, None, "America/New_York"),
            Err(ScheduleError::InvalidLocalTime)
        ));
    }
    let repeated_first =
        Schedule::parse("2027-11-07T01:30:00-04:00", None, "America/New_York").unwrap();
    let repeated_second =
        Schedule::parse("2027-11-07T01:30:00-05:00", None, "America/New_York").unwrap();
    assert_eq!(
        repeated_second.start_instant().as_second() - repeated_first.start_instant().as_second(),
        3600
    );
}

fn input() -> DraftInput {
    DraftInput {
        name: "  Fixture Festival  ".into(),
        description: "Line one\nLine two".into(),
        location: "Fixture City".into(),
        venue: "Fixture Hall".into(),
        schedule: Some(schedule()),
        tickets: vec![TicketType {
            name: "Regular".into(),
            price_idr: 150_000,
            quantity: 100,
            sale_start: instant("2026-12-01T00:00:00Z"),
            sale_end: instant("2027-01-01T00:00:00Z"),
        }],
    }
}

#[test]
fn draft_input_is_trimmed_and_bounded() {
    let clean = input().normalized().unwrap();
    assert_eq!(clean.name, "Fixture Festival");
    assert_eq!(clean.description, "Line one\nLine two");

    let mut long_name = input();
    long_name.name = "n".repeat(121);
    assert_eq!(long_name.normalized().unwrap_err().field, "name");

    let mut control = input();
    control.venue = "Hall\u{7}".into();
    assert_eq!(control.normalized().unwrap_err().field, "venue");

    let mut line_break_in_name = input();
    line_break_in_name.name = "A\nB".into();
    assert_eq!(line_break_in_name.normalized().unwrap_err().field, "name");

    // A draft may be saved before it has a name.
    let mut blank = input();
    blank.name = "   ".into();
    assert_eq!(blank.normalized().unwrap().name, "");
}

#[test]
fn ticket_types_are_bounded_and_have_ordered_sale_windows() {
    let mut free = input();
    free.tickets[0].price_idr = 0;
    assert!(free.normalized().is_ok());

    for break_it in [
        (|i: &mut DraftInput| i.tickets[0].price_idr = -1) as fn(&mut DraftInput),
        |i| i.tickets[0].price_idr = 100_000_001,
        |i| i.tickets[0].quantity = 0,
        |i| i.tickets[0].quantity = 1_000_001,
        |i| i.tickets[0].name = "  ".into(),
        |i| i.tickets[0].sale_end = i.tickets[0].sale_start,
        |i| i.tickets[0].sale_end = instant("2026-11-01T00:00:00Z"),
        |i| i.tickets = vec![i.tickets[0].clone(); 21],
    ] {
        let mut broken = input();
        break_it(&mut broken);
        assert_eq!(broken.normalized().unwrap_err().field, "tickets");
    }
    let mut twenty = input();
    twenty.tickets = vec![twenty.tickets[0].clone(); 20];
    assert!(twenty.normalized().is_ok());
}

#[test]
fn images_are_accepted_by_their_bytes_and_never_by_the_declared_type_alone() {
    let png = b"\x89PNG\r\n\x1a\nrest";
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0];
    let webp = b"RIFF\x10\0\0\0WEBPVP8 ";
    assert_eq!(sniff_media("image/png", png), Some("image/png"));
    assert_eq!(sniff_media("IMAGE/PNG ", png), Some("image/png"));
    assert_eq!(sniff_media("image/jpeg", &jpeg), Some("image/jpeg"));
    assert_eq!(sniff_media("image/webp", webp), Some("image/webp"));
    // The declared type must agree with the bytes.
    assert_eq!(sniff_media("image/jpeg", png), None);
    // Vector and text content are refused even when declared as an image.
    assert_eq!(
        sniff_media("image/png", b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
        None
    );
    assert_eq!(sniff_media("image/svg+xml", b"<svg/>"), None);
    assert_eq!(sniff_media("image/png", b""), None);
    assert_eq!(sniff_media("image/webp", b"RIFF\x10\0\0\0WAVEfmt "), None);
}
