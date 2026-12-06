use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

use kemxtri_activities::{
    Activity, ActivityDetails, ActivityRecord, ActivityScope, ActivityStatus, SaleAvailability,
    Schedule, Verification, Visibility, postgres,
};
use uuid::Uuid;

const ACCOUNTS_DDL: &str = include_str!("../../../../services/core/api/src/auth/schema.sql");
const CORE_DDL: &str =
    include_str!("../../../../services/core/migrations/202612050001_hub_data.sql");
const FIXTURE: &str = include_str!("fixtures/postgres_activity.sql");

#[test]
#[ignore = "requires a disposable local PostgreSQL cluster and psql"]
fn postgres_drafts_and_public_projection() {
    let psql = env::var_os("KEMXTRI_F02_05_PSQL").expect("set the path to psql");
    let port: u16 = env::var("KEMXTRI_F02_05_PG_PORT")
        .expect("set the isolated PostgreSQL loopback port")
        .parse()
        .unwrap();
    let mut command = Command::new(psql);
    command.env_clear();
    #[cfg(windows)]
    command.env(
        "SystemRoot",
        env::var_os("SystemRoot").expect("Windows system directory"),
    );
    let mut child = command
        .env("PGCONNECT_TIMEOUT", "5")
        .args([
            "-X",
            "--no-password",
            "--quiet",
            "--no-align",
            "--tuples-only",
            "--field-separator",
            "\t",
            "--set=ON_ERROR_STOP=1",
            "--host=127.0.0.1",
            "--username=f0205_fixture",
            "--dbname=postgres",
            "--port",
            &port.to_string(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sql = format!(
        "BEGIN;
         CREATE SCHEMA accounts;
         {ACCOUNTS_DDL}
         {CORE_DDL}
         INSERT INTO organizers.organizers (id) VALUES
             ('00000000-0000-0000-0000-000000000001'), ('00000000-0000-0000-0000-000000000002');
         INSERT INTO activities.activities (id, organizer_id) VALUES
             ('00000000-0000-0000-0000-000000000003', '00000000-0000-0000-0000-000000000001');
         {migration}
         PREPARE create_draft AS {create}
         PREPARE get_draft AS {get}
         PREPARE update_draft AS {update}
         PREPARE get_candidate AS {candidate}
         {FIXTURE}
         ROLLBACK;",
        migration = postgres::MIGRATION,
        create = postgres::CREATE_DRAFT,
        get = postgres::GET_DRAFT,
        update = postgres::UPDATE_DRAFT,
        candidate = postgres::GET_PUBLIC_CANDIDATE,
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(sql.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout).unwrap();
    let rows: Vec<_> = rows.lines().collect();
    let [row] = rows.as_slice() else {
        panic!("expected one candidate row");
    };
    let columns: [&str; 14] = row
        .split('\t')
        .collect::<Vec<_>>()
        .try_into()
        .expect("candidate columns");
    let [
        id,
        organizer,
        "PUBLISHED",
        "PUBLIC",
        name,
        description,
        location,
        venue,
        profile,
        "",
        start,
        end,
        zone,
        revision,
    ] = columns
    else {
        panic!("unexpected candidate columns");
    };

    let scope = ActivityScope {
        organizer_id: organizer.parse().unwrap(),
        activity_id: id.parse().unwrap(),
    };
    let record = ActivityRecord {
        activity: Activity {
            scope,
            status: ActivityStatus::Published,
            visibility: Visibility::Public,
            schedule: Some(
                Schedule::from_instants(start.parse().unwrap(), Some(end.parse().unwrap()), zone)
                    .unwrap(),
            ),
        },
        details: ActivityDetails {
            name: name.into(),
            description: description.into(),
            location: location.into(),
            venue: venue.into(),
            profile_media_id: Some(profile.parse().unwrap()),
            banner_media_id: None,
        },
        revision: revision.parse().unwrap(),
    };
    let now = "2026-12-05T00:00:00Z".parse().unwrap();
    let approved = Verification {
        organizer_id: scope.organizer_id,
        approved: true,
    };
    let other_tenant = Verification {
        organizer_id: Uuid::from_u128(2),
        ..approved
    };
    let sale = SaleAvailability {
        scope,
        window: now.."2027-01-01T17:30:00Z".parse().unwrap(),
        has_available_tickets: true,
    };
    assert!(record.public_projection(None, Some(&sale), now).is_none());
    assert!(
        record
            .public_projection(Some(other_tenant), Some(&sale), now)
            .is_none()
    );
    assert!(
        record
            .public_projection(Some(approved), None, now)
            .is_none()
    );
    assert!(
        record
            .public_projection(Some(approved), Some(&sale), sale.window.end)
            .is_none()
    );

    let public = record
        .public_projection(Some(approved), Some(&sale), now)
        .unwrap();
    assert_eq!(public.id, Uuid::from_u128(4));
    assert_eq!(public.name, "Public fixture");
    assert_eq!(public.description, "Public details");
    assert_eq!(public.location, "Jakarta");
    assert_eq!(public.venue, "Hall B");
    assert_eq!(
        public.schedule.start().to_string(),
        "2027-01-02T00:30:00+07:00[Asia/Jakarta]"
    );
}
