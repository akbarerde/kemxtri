use kemxtri_kernel::clock::SystemClock;
use kemxtri_organizer::{
    Organizer,
    catalog::{
        self, Calibration, Catalog, CatalogVariant, ClosureSide, FeatureCombination, PriceMatch,
    },
};
use kemxtri_organizer_core::price::{PriceError, PriceItem, PriceTable, price_order};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use postgres::error::SqlState;
use serde_json::{Value, json};

fn material(name: &str, tier_rp: u32, minimum_qty: u32) -> Value {
    json!({
        "name": name,
        "tiers": [{"minQty": 1, "priceRp": 2000}, {"minQty": 100, "priceRp": tier_rp}],
        "minimumQty": minimum_qty, "gramsPer100": 80
    })
}

fn price_json(version: u32, materials: Vec<Value>) -> Value {
    json!({
        "version": version,
        "publishedAtMs": if version == 0 { 0 } else { 1_800_000_000_000_u64 + u64::from(version) },
        "materials": materials, "qrRp": 100, "numberRp": 50, "taxRateBp": null,
        "leadDays": 5, "quoteAbove": 1000
    })
}

fn baseline() -> Value {
    price_json(
        1,
        vec![
            material("Baseline Paper", 1500, 100),
            material("Art Paper", 1500, 1),
            material("Tyvek® Paper", 1700, 100),
            material("Polyester", 1800, 100),
            material("Satin", 1900, 100),
            material("Tissue", 1600, 100),
            material("LMO Paper", 1550, 1),
        ],
    )
}

fn item(material: &str, quantity: u32, qr: bool, number: bool) -> PriceItem {
    PriceItem {
        material: material.to_owned(),
        quantity,
        qr,
        number,
    }
}

#[test]
fn reproduces_f01_02_quote() {
    let table: PriceTable = serde_json::from_value(baseline()).unwrap();
    for (qr, number, unit) in [
        (false, false, 1500.0),
        (false, true, 1550.0),
        (true, false, 1600.0),
        (true, true, 1650.0),
    ] {
        let quote = price_order(&table, &[item("Baseline Paper", 100, qr, number)], 0).unwrap();
        assert_eq!(quote.lines[0].unit_rp, unit);
        assert_eq!(quote.total_rp, unit * 100.0);
    }
    let quote = |quantity| price_order(&table, &[item("Baseline Paper", quantity, true, true)], 0);
    assert_eq!(
        quote(99),
        Err(PriceError::BelowMinimum {
            item: 0,
            minimum: 100
        })
    );
    assert!(!quote(1000).unwrap().needs_quote);
    assert!(quote(1001).unwrap().needs_quote);
}

fn source_rows(tx: &Tx<'_>) -> Result<Vec<Value>, postgres::Error> {
    tx.query(
        "SELECT to_jsonb(t) FROM organizer.price_tables t ORDER BY version",
        &[],
    )?
    .iter()
    .map(|r| r.try_get(0))
    .collect()
}

fn variant<'a>(catalog: &'a Catalog, id: &str) -> &'a CatalogVariant {
    catalog.variants.iter().find(|v| v.id == id).unwrap()
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL 17 database migrated through catalog v1, with no prices"]
async fn reconciles_published_prices_and_limits_offers_on_postgres() {
    let pool = tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F03_01_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap();
    run(&pool, |tx| {
        let applied = tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM public.schema_migrations WHERE module = 'catalog' AND version = 1)",
            &[],
        )?;
        assert!(applied.try_get::<_, bool>(0)?, "apply the Core catalog migration before running this fixture");
        assert!(source_rows(tx)?.is_empty());
        for (version, state, json) in [
            (0_i64, "draft", price_json(0, vec![material("Tissue", 500, 100), material("Baseline Paper", 1500, 100)])),
            (1, "published", baseline()),
            (2, "published", price_json(2, vec![
                material(" art PAPER ", 1750, 1),
                material("Tyvek", 1800, 100),
                material("Tyvek(R) Paper", 1900, 100),
                material("Satin", 2100, 100),
                material("Polyester", 1800, 100),
                material("LMO", 1600, 100),
            ])),
        ] {
            tx.execute(
                "INSERT INTO organizer.price_tables
                    (version, json, state, saved_at_ms, revision, changed_by, changed_at_ms)
                 VALUES ($1, $2, $3, 150000, 9, 'synthetic-operator', 150001)",
                &[&version, &json, &state],
            )?;
        }
        let before = source_rows(tx)?;
        let historical = catalog::load(tx, Some(1))?.unwrap();
        assert_eq!(historical.variants.len(), 6);
        assert_eq!(historical.unmapped_materials, ["Baseline Paper"]);
        for v in &historical.variants {
            assert_eq!(v.template_revision, 1);
            assert!(matches!(v.price, PriceMatch::Matched(_)));
            assert!(v.offers.is_empty());
            // Seeded layout values are legacy assumptions until O-06 measures them.
            let p = &v.parameters;
            assert_eq!((p.calibration, p.evidence_ref.as_deref()), (Calibration::Assumed, None));
            assert_eq!(p.upload_formats, ["png", "jpeg", "pdf"]);
            assert_eq!((p.upload_max_bytes, p.font_min_pt, p.qr_min_module_mm), (Some(5 << 20), Some(5.0), Some(0.5)));
            assert_eq!((p.bleed_mm.is_some(), p.trim_tolerance_mm), (v.family == "paper", Some(0.01)));
            assert_eq!(
                (p.print_area_width_mm, p.print_area_height_mm, p.slot_width_mm, p.slot_height_mm),
                if v.family == "paper" { (Some(455.0), Some(315.0), Some(225.0), Some(20.0)) } else { (None, None, None, None) }
            );
            assert_eq!(
                p.slots_per_sheet,
                (v.family == "paper").then_some(kemxtri_production::SLOTS_PER_SHEET)
            );
        }
        let prices = historical.published_prices.as_ref().unwrap();
        assert_eq!((prices.table.version, prices.saved_at_ms, prices.revision), (1, 150000, 9));
        assert_eq!(prices.table.published_at_ms, 1_800_000_000_001.0);
        assert_eq!(price_order(&prices.table, &[item("Baseline Paper", 100, true, true)], 0).unwrap().total_rp, 165_000.0);

        let current = catalog::load(tx, None)?.unwrap();
        assert!(current.variants.iter().all(|v| v.offers.is_empty()));
        let clock = SystemClock;
        let audit = Audit::new("synthetic-operator", 150001);
        let legacy = Organizer::new(tx, &clock, &audit);
        assert_eq!(legacy.latest_published()?, Some(current.published_prices.as_ref().unwrap().table.clone()));
        assert_eq!(legacy.price_draft(&[])?.materials[0].name, "Tissue");
        let PriceMatch::Matched(art) = &variant(&current, "paper-art").price else {
            panic!("the current Art Paper tier was lost");
        };
        assert_eq!(art.name, " art PAPER ");
        assert_eq!((art.minimum_qty, art.grams_per_100, art.tiers[1].price_rp), (1, 80, 1750));
        let quote = |qty| price_order(
            &current.published_prices.as_ref().unwrap().table, &[item(&art.name, qty, true, true)], 0
        ).unwrap().lines[0].unit_rp;
        assert_eq!([quote(99), quote(100)], [2150.0, 1900.0]);
        assert_eq!(variant(&current, "fabric-tissue").price, PriceMatch::Missing);
        assert_eq!(variant(&current, "paper-tyvek").price,
            PriceMatch::Ambiguous(vec!["Tyvek".into(), "Tyvek(R) Paper".into()]));
        assert!(catalog::load(tx, Some(0))?.is_none());
        assert!(catalog::load(tx, Some(42))?.is_none());
        assert_eq!(catalog::load(tx, None)?.unwrap(), current);

        // Temporary approvals are synthetic and never reflect pilot availability.
        let uncalibrated = tx.atomically("assumed_revision", || tx.batch(
            "INSERT INTO catalog.print_template_approvals (variant_id, revision, feature_combination,
                 closure_side, printer_profile, evidence_ref, parameters)
             VALUES ('paper-art', 1, 'qr', 'left', 'synthetic-a', 'synthetic-only', '{\"fixture\":true}')"
        )).unwrap_err();
        assert_eq!(uncalibrated.code(), Some(&SqlState::FOREIGN_KEY_VIOLATION));
        for set in [
            "calibration = 'calibrated'",
            "calibration = 'calibrated', evidence_ref = 'synthetic-only'",
            "evidence_ref = ' '",
            "font_min_pt = 0",
            "upload_formats = '{}'",
        ] {
            let rejected = tx.atomically("incomplete_calibration", || tx.batch(&format!(
                "UPDATE catalog.print_template_revisions SET {set} WHERE variant_id = 'fabric-satin'"
            ))).unwrap_err();
            assert_eq!(rejected.code(), Some(&SqlState::CHECK_VIOLATION), "{set}");
        }
        tx.batch(
            "UPDATE catalog.print_template_revisions
                SET calibration = 'calibrated', evidence_ref = 'synthetic-only',
                    print_area_width_mm = COALESCE(print_area_width_mm, 1), print_area_height_mm = COALESCE(print_area_height_mm, 1),
                    slot_width_mm = COALESCE(slot_width_mm, 1), slot_height_mm = COALESCE(slot_height_mm, 1),
                    slots_per_sheet = COALESCE(slots_per_sheet, 1), bleed_mm = COALESCE(bleed_mm, 0)",
        )?;
        let rejected = tx.atomically("incomplete_template", || tx.batch(
            "INSERT INTO catalog.print_template_approvals
             VALUES ('paper-art', 1, 'qr', 'left', 'synthetic-a', '', '{}'::jsonb)"
        )).unwrap_err();
        assert_eq!(rejected.code(), Some(&SqlState::CHECK_VIOLATION));
        tx.batch(
            "UPDATE catalog.product_variants
                SET approved_price = (SELECT json FROM catalog.legacy_price_tables WHERE version = 2),
                    approved_price_generation = 0
                WHERE id <> 'fabric-polyester';
             UPDATE catalog.product_variants SET is_available = true WHERE id <> 'paper-lmo';
             INSERT INTO catalog.print_template_approvals
                SELECT variant_id, revision, feature, side, profile, 'synthetic-only',
                       jsonb_build_object('fixture', true)
                FROM catalog.print_template_revisions
                CROSS JOIN (VALUES ('plain', 'right', 'synthetic-b'), ('qr', 'left', 'synthetic-a'),
                                   ('number', 'left', 'synthetic-b')) AS scope(feature, side, profile)
                WHERE variant_id <> 'fabric-satin';"
        )?;
        let demoted = tx.atomically("demote_approved_revision", || tx.batch(
            "UPDATE catalog.print_template_revisions SET calibration = 'assumed' WHERE variant_id = 'paper-art'"
        )).unwrap_err();
        assert_eq!(demoted.code(), Some(&SqlState::FOREIGN_KEY_VIOLATION));
        let approved = catalog::load(tx, None)?.unwrap();
        assert!(approved.variants.iter().all(|v| v.parameters.calibration == Calibration::Calibrated));
        let scopes: Vec<_> = variant(&approved, "paper-art").offers.iter().map(|offer| (
            offer.feature_combination, offer.closure_side, offer.printer_profile.as_str(),
        )).collect();
        assert_eq!(scopes, [
            (FeatureCombination::Number, ClosureSide::Left, "synthetic-b"),
            (FeatureCombination::Plain, ClosureSide::Right, "synthetic-b"),
            (FeatureCombination::Qr, ClosureSide::Left, "synthetic-a"),
        ]);
        let art = variant(&approved, "paper-art");
        assert!(art.offer_for(FeatureCombination::Qr, ClosureSide::Left, "synthetic-a").is_some());
        for (feature, side, profile) in [
            (FeatureCombination::Qr, ClosureSide::Right, "synthetic-a"),
            (FeatureCombination::Qr, ClosureSide::Left, "synthetic-b"),
            (FeatureCombination::QrNumber, ClosureSide::Left, "synthetic-a"),
        ] {
            assert!(art.offer_for(feature, side, profile).is_none());
        }
        for id in ["paper-tyvek", "fabric-tissue", "fabric-satin", "fabric-polyester", "paper-lmo"] {
            assert!(variant(&approved, id).offers.is_empty());
        }
        assert!(variant(&catalog::load(tx, Some(1))?.unwrap(), "paper-art").offers.is_empty());
        assert_eq!(source_rows(tx)?, before);

        let rollback = tx.atomically("simulated_reimport", || -> Result<(), CommandError> {
            tx.batch("UPDATE organizer.price_tables SET json = jsonb_set(json, '{qrRp}', '101') WHERE version = 2")?;
            assert!(variant(&catalog::load(tx, None)?.unwrap(), "paper-art").offers.is_empty());
            // Roll back the simulated reuse of the version inside the test.
            Err(CommandError::signed_out())
        });
        assert!(matches!(rollback, Err(CommandError::Unauthorized { .. })));
        assert_eq!(source_rows(tx)?, before);

        let rollback = tx.atomically("simulated_source_reset", || -> Result<(), CommandError> {
            tx.batch("INSERT INTO audit.target_generations (target_type, generation)
                      VALUES ('organizer.price_tables', 1)")?;
            assert_eq!(source_rows(tx)?, before);
            assert!(variant(&catalog::load(tx, None)?.unwrap(), "paper-art").offers.is_empty());
            Err(CommandError::signed_out())
        });
        assert!(matches!(rollback, Err(CommandError::Unauthorized { .. })));

        tx.batch(
            "INSERT INTO catalog.print_template_revisions (variant_id, revision, upload_formats)
                 VALUES ('paper-art', 2, ARRAY['pdf']);
             UPDATE catalog.product_variants SET current_template_revision = 2 WHERE id = 'paper-art';",
        )?;
        let revised = catalog::load(tx, None)?.unwrap();
        let art = variant(&revised, "paper-art");
        assert_eq!(art.template_revision, 2);
        assert!(art.offers.is_empty());
        assert_eq!(art.parameters.calibration, Calibration::Assumed);
        assert_eq!(art.parameters.upload_formats, ["pdf"]);

        tx.batch("UPDATE catalog.product_variants SET is_available = true WHERE id = 'paper-lmo'")?;
        assert!(!variant(&catalog::load(tx, None)?.unwrap(), "paper-lmo").offers.is_empty());
        assert_eq!(legacy.publish_prices()?, 3);
        assert_eq!(catalog::load(tx, None)?.unwrap().published_prices.unwrap().table.version, 3);
        assert!(variant(&catalog::load(tx, Some(2))?.unwrap(), "paper-lmo").offers.is_empty());
        assert_eq!(source_rows(tx)?[..2], before[1..]);
        Ok(())
    }).await.unwrap();
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "run by tests/contract/f03-01-catalog.ps1 after an identical version 2 reimport with --wipe"]
async fn reimported_source_cannot_reuse_old_approvals() {
    let pool = tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F03_01_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap();
    run(&pool, |tx| {
        let catalog = catalog::load(tx, None)?.unwrap();
        assert_eq!(catalog.published_prices.unwrap().table.version, 2);
        for v in &catalog.variants {
            assert!(
                v.offers.is_empty(),
                "{} reused an approval from the old source generation",
                v.id
            );
            // Art Paper moved to an unmeasured revision 2 earlier in the fixture.
            let expected = if v.id == "paper-art" {
                Calibration::Assumed
            } else {
                Calibration::Calibrated
            };
            assert_eq!(v.parameters.calibration, expected, "{}", v.id);
        }
        Ok(())
    })
    .await
    .unwrap();
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}
