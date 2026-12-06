//! F03-03: QR UID capacity against a disposable PostgreSQL 17 database migrated
//! through every Core module, with synthetic Studio history. Concurrent checkouts
//! run on separate connections and write a stand-in invoice row on the same
//! transaction as their reservation (F03-04 builds the real invoice).

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use kemxtri_api::{
    auth,
    services::{
        self,
        uid_capacity::{self, UidCapacityError, UidSpace},
    },
};
use kemxtri_postgres::{Audit, Pool, SYSTEM_MIGRATIONS, error::CommandError, migrate, run};
use kemxtri_studio_directory::StudioDirectory;
use postgres::error::SqlState;
use uuid::Uuid;

const HISTORY: &str =
    include_str!("../../modules/production/tests/fixtures/legacy-studio-codes.tsv");
const ORGANIZER_A: Uuid = Uuid::from_u128(1);
const ORGANIZER_B: Uuid = Uuid::from_u128(2);
const FAR_FUTURE_MS: i64 = 4_102_444_800_000;

fn space(item: u128, prefix: &str, digits: u32, quantity: u32) -> UidSpace {
    UidSpace {
        item_id: Uuid::from_u128(item),
        prefix: prefix.into(),
        digits,
        quantity,
    }
}

fn literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

async fn query_text(pool: &Pool, sql: &'static str) -> String {
    run(pool, move |tx| {
        Ok(tx.query_one(sql, &[])?.get::<_, String>(0))
    })
    .await
    .unwrap()
}

/// The database's own clock, which decides expiry, in milliseconds.
async fn db_now_ms(pool: &Pool) -> i64 {
    query_text(
        pool,
        "SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint::text",
    )
    .await
    .parse()
    .unwrap()
}

/// Waits until some session waits for a lock on `relation`.
async fn wait_for_lock_wait(pool: &Pool, relation: &'static str, other: &dyn Fn() -> bool) {
    let sql = format!(
        "SELECT count(*)::text FROM pg_locks WHERE NOT granted AND locktype = 'relation'
           AND relation = '{relation}'::regclass"
    );
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let waiting = run(pool, {
            let sql = sql.clone();
            move |tx| Ok(tx.query_one(&sql, &[])?.get::<_, String>(0))
        })
        .await
        .unwrap();
        if waiting != "0" {
            return;
        }
        assert!(
            Instant::now() < deadline && !other(),
            "Nothing waited on {relation}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn execute(pool: &Pool, sql: String) {
    run(pool, move |tx| Ok(tx.batch(&sql)?)).await.unwrap();
}

/// Runs `sql`, expects SQLSTATE `state`, and rolls the transaction back either way.
async fn expect_sql_error(pool: &Pool, sql: String, state: SqlState) {
    let seen = Arc::new(Mutex::new(None));
    let captured = seen.clone();
    let _ = run(pool, move |tx| {
        *captured.lock().unwrap() = tx.batch(&sql).err().and_then(|e| e.code().cloned());
        Err::<(), _>(CommandError::database("rollback"))
    })
    .await;
    assert_eq!(seen.lock().unwrap().clone(), Some(state));
}

/// One checkout: reserve every space, then write the stand-in invoice, on one transaction.
/// `hold` signals once everything is written and waits for the release signal before commit.
async fn checkout(
    pool: &Pool,
    organizer: Uuid,
    operation: u128,
    spaces: Vec<UidSpace>,
    expires_at_ms: i64,
    hold: Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>,
) -> Result<(), UidCapacityError> {
    let failure = Arc::new(Mutex::new(None));
    let captured = failure.clone();
    let result = run(pool, move |tx| {
        let checkout = Uuid::from_u128(operation);
        let outcome = uid_capacity::reserve(tx, organizer, checkout, &spaces, expires_at_ms)
            .and_then(|()| {
                tx.execute(
                    "INSERT INTO public.f03_03_fixture_invoices (organizer_id, checkout_id)
                 VALUES ($1::text::uuid, $2::text::uuid) ON CONFLICT DO NOTHING",
                    &[&organizer.to_string(), &checkout.to_string()],
                )?;
                Ok(())
            });
        match outcome {
            Ok(()) => {
                if let Some((holding, go)) = hold {
                    holding.send(()).unwrap();
                    go.recv_timeout(Duration::from_secs(30)).unwrap();
                }
                Ok(())
            }
            Err(error) => {
                *captured.lock().unwrap() = Some(error);
                Err(CommandError::database("checkout rolled back"))
            }
        }
    })
    .await;
    match result {
        Ok(()) => Ok(()),
        Err(_) => Err(failure.lock().unwrap().take().unwrap()),
    }
}

async fn state(pool: &Pool, operation: u128) -> (i64, i64, i64) {
    let id = Uuid::from_u128(operation).to_string();
    run(pool, move |tx| {
        let row = tx.query_one(
            "SELECT (SELECT count(*) FROM wristbands.uid_capacity_reservations WHERE checkout_id = $1::text::uuid),
                    (SELECT count(*) FROM wristbands.uid_capacity_claims WHERE checkout_id = $1::text::uuid),
                    (SELECT count(*) FROM public.f03_03_fixture_invoices WHERE checkout_id = $1::text::uuid)",
            &[&id],
        )?;
        Ok((row.get(0), row.get(1), row.get(2)))
    })
    .await
    .unwrap()
}

async fn claims_like(pool: &Pool, pattern: &'static str, order: &'static str) -> String {
    run(pool, move |tx| {
        Ok(tx
            .query_one(
                &format!(
                    "SELECT coalesce(string_agg(code, ',' ORDER BY {order}), '')
                     FROM wristbands.uid_capacity_claims WHERE code LIKE $1"
                ),
                &[&pattern],
            )?
            .get::<_, String>(0))
    })
    .await
    .unwrap()
}

async fn load(pool: &Pool) {
    execute(
        pool,
        format!(
            "CREATE TABLE public.f03_03_fixture_invoices (
                 organizer_id uuid NOT NULL, checkout_id uuid PRIMARY KEY);
             INSERT INTO organizers.organizers (id) VALUES ('{ORGANIZER_A}'), ('{ORGANIZER_B}');"
        ),
    )
    .await;
    let mut sql = String::new();
    for line in HISTORY.lines() {
        let mut fields = line.split('\t');
        let (source, wristband, code) = (
            fields.next().unwrap(),
            fields.next().unwrap(),
            fields.next().unwrap(),
        );
        if let Some(status) = source.strip_prefix("hub_") {
            sql += &format!(
                "INSERT INTO studio.issued_codes (code, wristband_id, project_id, source, status, issued_at_ms)
                 VALUES ({}, {}, 'synthetic', 'imported', {}, 0);",
                literal(code),
                literal(wristband),
                literal(status)
            );
        } else {
            sql += &format!(
                "INSERT INTO wristbands.uid_legacy_print_codes VALUES ({}) ON CONFLICT DO NOTHING;",
                literal(code)
            );
        }
    }
    // Exhausted and near-exhausted spaces for the shortage and contention cases.
    sql += "INSERT INTO wristbands.uid_legacy_print_codes VALUES ('A1004X'), ('A10-6');
        INSERT INTO wristbands.uid_legacy_print_codes (code)
        SELECT prefix || lpad(n::text, digits, '0')
        FROM (VALUES ('B', 2, 99), ('C', 2, 99), ('Z', 1, 8), ('N', 1, 9), ('T', 1, 8))
             AS spaces(prefix, digits, stop)
        CROSS JOIN LATERAL generate_series(0, stop) AS n
        WHERE (prefix, n) NOT IN (('B', 11), ('C', 0), ('C', 10));";
    execute(pool, sql).await;
}

async fn registry_fingerprint(pool: &Pool) -> String {
    query_text(
        pool,
        "SELECT md5(coalesce(jsonb_agg(to_jsonb(c) ORDER BY code)::text, ''))
         FROM wristbands.legacy_issued_codes c",
    )
    .await
}

/// Starts the winner, holds its transaction open, starts the loser, waits until
/// PostgreSQL shows the loser waiting on the reservation lock, then lets the winner commit.
async fn race(
    pool: &Pool,
    (winner, winner_space): (u128, UidSpace),
    (loser, loser_space): (u128, UidSpace),
) {
    let (holding_tx, holding_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel();
    let first = {
        let pool = pool.clone();
        tokio::spawn(async move {
            checkout(
                &pool,
                ORGANIZER_A,
                winner,
                vec![winner_space],
                FAR_FUTURE_MS,
                Some((holding_tx, go_rx)),
            )
            .await
        })
    };
    tokio::task::spawn_blocking(move || holding_rx.recv_timeout(Duration::from_secs(30)).unwrap())
        .await
        .unwrap();
    let second = {
        let pool = pool.clone();
        tokio::spawn(async move {
            checkout(
                &pool,
                ORGANIZER_B,
                loser,
                vec![loser_space],
                FAR_FUTURE_MS,
                None,
            )
            .await
        })
    };
    wait_for_lock_wait(pool, "wristbands.uid_capacity_reservations", &|| {
        second.is_finished()
    })
    .await;
    go_tx.send(()).unwrap();
    first.await.unwrap().unwrap();
    assert!(matches!(
        second.await.unwrap(),
        Err(UidCapacityError::InsufficientCapacity)
    ));
    assert_eq!(state(pool, winner).await, (1, 1, 1));
    assert_eq!(state(pool, loser).await, (0, 0, 0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires a disposable, empty PostgreSQL 17 database in KEMXTRI_F03_03_DATABASE_URL"]
async fn reserves_uid_capacity_atomically() {
    let url = std::env::var("KEMXTRI_F03_03_DATABASE_URL").unwrap();
    let pool = tokio::task::spawn_blocking(move || {
        let pool = Pool::connect(&url).unwrap();
        let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
        modules.extend(services::migrations());
        migrate(&pool, &modules).unwrap();
        pool
    })
    .await
    .unwrap();
    println!(
        "PostgreSQL {}",
        query_text(&pool, "SHOW server_version").await
    );
    load(&pool).await;
    let before = registry_fingerprint(&pool).await;

    // Fail closed until the legacy history is recorded for the registry's current state.
    let result = checkout(
        &pool,
        ORGANIZER_A,
        101,
        vec![space(1, "Z", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(result, Err(UidCapacityError::CoverageUnavailable)));
    assert_eq!(state(&pool, 101).await, (0, 0, 0));
    execute(
        &pool,
        "SELECT wristbands.record_uid_legacy_coverage('synthetic', ARRAY['A1004X'])".into(),
    )
    .await;
    expect_sql_error(
        &pool,
        "SELECT wristbands.record_uid_legacy_coverage('', ARRAY[]::text[])".into(),
        SqlState::INVALID_PARAMETER_VALUE,
    )
    .await;

    // Requests that break the numbering rules reserve nothing.
    for invalid in [
        vec![],
        vec![space(1, "ABCDE", 1, 1)],
        vec![space(1, "é", 1, 1)],
        vec![space(1, "x\n", 1, 1)],
        vec![space(1, "A", 11, 1)],
        vec![space(1, "A", 0, 1)],
        vec![space(1, "A", 4, 0)],
        vec![space(1, "A", 4, 1), space(1, "A1", 3, 1)],
    ] {
        let result = checkout(&pool, ORGANIZER_A, 102, invalid, FAR_FUTURE_MS, None).await;
        assert!(
            matches!(result, Err(UidCapacityError::Invalid(_))),
            "{result:?}"
        );
    }
    let past = checkout(
        &pool,
        ORGANIZER_A,
        102,
        vec![space(1, "A", 4, 1)],
        1_000,
        None,
    )
    .await;
    assert!(matches!(past, Err(UidCapacityError::Invalid(_))));
    assert_eq!(state(&pool, 102).await, (0, 0, 0));

    // Exact history: lowercase prefixes are capitalized, retired and unsynchronized codes
    // are skipped, and `a1004` printed in lowercase also blocks `A1004`.
    let history = vec![
        space(1, "a1", 3, 3),
        space(2, "q", 10, 1),
        space(3, "", 4, 8),
    ];
    checkout(
        &pool,
        ORGANIZER_A,
        103,
        history.clone(),
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    let mut reversed = history.clone();
    reversed.reverse();
    checkout(&pool, ORGANIZER_A, 103, reversed, FAR_FUTURE_MS, None)
        .await
        .unwrap();
    assert_eq!(state(&pool, 103).await, (1, 12, 1));
    assert_eq!(
        claims_like(&pool, "%", "code").await,
        "0000,0001,0002,0003,0004,0005,0006,0008,A1005,A1006,A1007,Q0000000000"
    );
    let different = checkout(
        &pool,
        ORGANIZER_A,
        103,
        vec![space(1, "a1", 3, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(different, Err(UidCapacityError::Invalid(_))));

    // Overlapping formats: the narrower space is filled first.
    checkout(
        &pool,
        ORGANIZER_A,
        104,
        vec![space(1, "C", 2, 1), space(2, "C0", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    assert_eq!(claims_like(&pool, "C%", "item_id").await, "C10,C00");

    // One short space stops the whole checkout before any invoice exists.
    let short = checkout(
        &pool,
        ORGANIZER_A,
        105,
        vec![space(1, "FR", 1, 1), space(2, "N", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(short, Err(UidCapacityError::InsufficientCapacity)));
    assert_eq!(state(&pool, 105).await, (0, 0, 0));
    checkout(
        &pool,
        ORGANIZER_A,
        106,
        vec![space(1, "FR", 1, 10)],
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    assert_eq!(state(&pool, 106).await, (1, 10, 1));

    // Two checkouts on separate connections, one code left: identical spaces, then
    // different formats that produce the same full code.
    race(
        &pool,
        (107, space(1, "Z", 1, 1)),
        (108, space(2, "z", 1, 1)),
    )
    .await;
    race(
        &pool,
        (109, space(1, "B1", 1, 1)),
        (110, space(2, "B", 2, 1)),
    )
    .await;
    assert_eq!(claims_like(&pool, "B%", "code").await, "B11");

    // Studio registers through the unchanged register_codes: a reserved code, in any
    // letter case, comes back as taken while other codes in the same batch are accepted.
    let register = |codes: Vec<String>| {
        let pool = pool.clone();
        async move {
            run(&pool, move |tx| {
                Ok(StudioDirectory::new(tx, &Audit::new("tester", 0))
                    .register_codes("band", "project", "imported", &codes, 0)?)
            })
            .await
            .unwrap()
        }
    };
    let batch = vec!["B11".to_owned(), "b11".to_owned(), "UNRESERVED".to_owned()];
    assert_eq!(register(batch.clone()).await, ["B11", "b11"]);
    assert_eq!(register(batch).await, ["B11", "b11"]);
    assert_eq!(
        query_text(
            &pool,
            "SELECT string_agg(code, ',' ORDER BY code) FROM studio.issued_codes
             WHERE code IN ('B11', 'b11', 'UNRESERVED')"
        )
        .await,
        "UNRESERVED"
    );
    expect_sql_error(
        &pool,
        "UPDATE studio.issued_codes SET code = 'B11' WHERE code = 'UNRESERVED'".into(),
        SqlState::UNIQUE_VIOLATION,
    )
    .await;
    execute(
        &pool,
        "DELETE FROM studio.issued_codes WHERE code = 'UNRESERVED'".into(),
    )
    .await;

    // Three nested formats fill from the narrowest outward.
    checkout(
        &pool,
        ORGANIZER_A,
        114,
        vec![
            space(1, "K", 3, 1),
            space(2, "K1", 2, 1),
            space(3, "K12", 1, 1),
        ],
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    assert_eq!(claims_like(&pool, "K%", "item_id").await, "K000,K100,K120");
    let nested = checkout(
        &pool,
        ORGANIZER_A,
        115,
        vec![space(1, "K12", 1, 10)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(
        nested,
        Err(UidCapacityError::InsufficientCapacity)
    ));

    // Ten digits with the top value used.
    execute(
        &pool,
        "INSERT INTO wristbands.uid_legacy_print_codes VALUES ('M9999999999')".into(),
    )
    .await;
    checkout(
        &pool,
        ORGANIZER_A,
        116,
        vec![space(1, "M", 10, 2)],
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    assert_eq!(
        claims_like(&pool, "M%", "code").await,
        "M0000000000,M0000000001"
    );

    // The SQL function enforces its own bounds when called without the Rust checks.
    for (quantity, state) in [
        (11, SqlState::RAISE_EXCEPTION),
        (1_000_001, SqlState::INVALID_PARAMETER_VALUE),
    ] {
        expect_sql_error(
            &pool,
            format!(
                "SELECT wristbands.reserve_uid_capacity('{ORGANIZER_A}', '{}', jsonb_build_array(
                     jsonb_build_object('item_id', '{}', 'prefix', 'X', 'digits', 1, 'quantity', {quantity})),
                     clock_timestamp() + interval '1 hour')",
                Uuid::from_u128(117),
                Uuid::from_u128(1)
            ),
            state,
        )
        .await;
    }
    assert_eq!(state(&pool, 117).await, (0, 0, 0));

    // A Studio transaction that is still open makes the reservation wait, then it sees the code.
    let (holding_tx, holding_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel();
    let studio = {
        let pool = pool.clone();
        tokio::spawn(async move {
            run(&pool, move |tx| {
                tx.batch(
                    "INSERT INTO studio.issued_codes (code, wristband_id, project_id, source, status, issued_at_ms)
                     VALUES ('W5', 'band', 'project', 'imported', 'active', 0)",
                )?;
                holding_tx.send(()).unwrap();
                go_rx.recv_timeout(Duration::from_secs(30)).unwrap();
                Ok(())
            })
            .await
        })
    };
    tokio::task::spawn_blocking(move || holding_rx.recv_timeout(Duration::from_secs(30)).unwrap())
        .await
        .unwrap();
    let waiting = {
        let pool = pool.clone();
        tokio::spawn(async move {
            checkout(
                &pool,
                ORGANIZER_A,
                118,
                vec![space(1, "W", 1, 9)],
                FAR_FUTURE_MS,
                None,
            )
            .await
        })
    };
    wait_for_lock_wait(&pool, "studio.issued_codes", &|| waiting.is_finished()).await;
    go_tx.send(()).unwrap();
    studio.await.unwrap().unwrap();
    waiting.await.unwrap().unwrap();
    assert_eq!(
        claims_like(&pool, "W%", "code").await,
        "W0,W1,W2,W3,W4,W6,W7,W8,W9"
    );
    execute(
        &pool,
        "DELETE FROM studio.issued_codes WHERE code = 'W5'".into(),
    )
    .await;

    // Expiry holds capacity until the caller settles the payment and releases it.
    let expires = db_now_ms(&pool).await + 3_000;
    checkout(
        &pool,
        ORGANIZER_A,
        111,
        vec![space(1, "T", 1, 1)],
        expires,
        None,
    )
    .await
    .unwrap();
    let release = |organizer: Uuid, operation: u128| {
        let pool = pool.clone();
        async move {
            run(&pool, move |tx| {
                Ok(
                    uid_capacity::release_expired(tx, organizer, Uuid::from_u128(operation))
                        .unwrap(),
                )
            })
            .await
            .unwrap()
        }
    };
    assert!(!release(ORGANIZER_A, 111).await);
    while db_now_ms(&pool).await <= expires + 200 {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let held = checkout(
        &pool,
        ORGANIZER_B,
        112,
        vec![space(1, "T", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(held, Err(UidCapacityError::InsufficientCapacity)));
    assert!(release(ORGANIZER_A, 111).await);
    assert!(!release(ORGANIZER_A, 111).await);
    assert_eq!(state(&pool, 111).await, (1, 0, 1));
    let released = checkout(
        &pool,
        ORGANIZER_A,
        111,
        vec![space(1, "T", 1, 1)],
        expires,
        None,
    )
    .await;
    assert!(matches!(released, Err(UidCapacityError::Released)));
    checkout(
        &pool,
        ORGANIZER_B,
        112,
        vec![space(1, "T", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await
    .unwrap();
    assert_eq!(state(&pool, 112).await, (1, 1, 1));

    // A registry reset after the coverage was recorded fails closed again.
    execute(
        &pool,
        "INSERT INTO audit.target_generations VALUES ('studio.issued_codes', 1)".into(),
    )
    .await;
    let reset = checkout(
        &pool,
        ORGANIZER_B,
        113,
        vec![space(1, "Y", 1, 1)],
        FAR_FUTURE_MS,
        None,
    )
    .await;
    assert!(matches!(reset, Err(UidCapacityError::CoverageUnavailable)));
    assert_eq!(state(&pool, 113).await, (0, 0, 0));
    assert_eq!(registry_fingerprint(&pool).await, before);
    println!(
        "PASS: coverage gate, exact history, overlap, atomic rollback, contended checkouts, registry guard, retry and release"
    );
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}
