#[path = "../../src/wristband_batches.rs"]
mod wristband_batches;

use std::collections::{HashMap, HashSet};
use std::{env, fs, path::PathBuf};

use serde_json::{Value, json};
use wristband_batches::*;

const ARTWORK: &str = "c8ac8a00768935077368d8e75bfa4eaadf9c41ff7961e187ad31fb807b50ec9d";

fn approval(order_item_id: &str) -> ApprovedArtwork<'_> {
    ApprovedArtwork {
        order_item_id,
        design_revision: "fixture-design-a-r1",
        template_version: "fixture-template-v1",
        artwork_sha256: ARTWORK,
    }
}

fn simple_item<'a>(id: &'a str, batches: &'a [BatchSlice<'a>]) -> OrderItem<'a> {
    OrderItem {
        id,
        cancelled: false,
        quantity: 1,
        batches,
        numbering: None,
        qr: None,
        allocated_codes: &[],
    }
}

fn confirmed<'a>(items: &'a [OrderItem<'a>]) -> Order<'a> {
    Order {
        status: OrderStatus::Confirmed,
        items,
    }
}

fn legacy(code: &str) -> LegacyPrint<'_> {
    LegacyPrint {
        code,
        project_id: "fixture-project",
        wristband_id: "fixture-wristband",
    }
}

#[test]
fn reconciliation_preserves_exact_text_links_and_registration_status() {
    let registry = [
        LegacyRegistration {
            print: legacy("vip-00Af"),
            status: LegacyStatus::Registered,
        },
        LegacyRegistration {
            print: legacy("A1001"),
            status: LegacyStatus::Retired,
        },
        LegacyRegistration {
            print: legacy("a1001"),
            status: LegacyStatus::Registered,
        },
    ];
    let printed = [legacy("vip-00Af"), legacy("A1001"), legacy("vip-00Af")];
    let matched = reconcile_legacy(&registry, &printed).unwrap();
    assert_eq!(matched.len(), 3);
    assert_eq!(matched["vip-00Af"].print, legacy("vip-00Af"));
    assert_eq!(matched["vip-00Af"].status, LegacyStatus::Registered);
    assert_eq!(matched["A1001"].status, LegacyStatus::Retired);
    assert_eq!(matched["a1001"].status, LegacyStatus::Registered);

    for code in ["pending-010", "VIP-00AF"] {
        assert_eq!(
            reconcile_legacy(&registry, &[legacy(code)]).unwrap_err(),
            BatchError::UnmatchedPrint
        );
    }
    for print in [
        LegacyPrint {
            project_id: "other-project",
            ..legacy("vip-00Af")
        },
        LegacyPrint {
            wristband_id: "other-wristband",
            ..legacy("vip-00Af")
        },
    ] {
        assert_eq!(
            reconcile_legacy(&registry, &[print]).unwrap_err(),
            BatchError::ConflictingLegacyOwner,
        );
    }
}

#[test]
fn reconciliation_requires_a_code_project_and_wristband_from_both_sources() {
    for value in ["", "  \t"] {
        for invalid in [
            LegacyPrint {
                code: value,
                ..legacy("vip-00Af")
            },
            LegacyPrint {
                project_id: value,
                ..legacy("vip-00Af")
            },
            LegacyPrint {
                wristband_id: value,
                ..legacy("vip-00Af")
            },
        ] {
            let valid = [LegacyRegistration {
                print: legacy("vip-00Af"),
                status: LegacyStatus::Registered,
            }];
            assert_eq!(
                reconcile_legacy(&valid, std::slice::from_ref(&invalid)).unwrap_err(),
                BatchError::IncompleteLegacyIdentity,
            );
            let registry = [LegacyRegistration {
                print: invalid,
                status: LegacyStatus::Registered,
            }];
            assert_eq!(
                reconcile_legacy(&registry, &[]).unwrap_err(),
                BatchError::IncompleteLegacyIdentity,
            );
        }
    }
    let padded = legacy(" vip-00Af ");
    let registry = [LegacyRegistration {
        print: legacy(" vip-00Af "),
        status: LegacyStatus::Registered,
    }];
    let matched = reconcile_legacy(&registry, &[padded]).unwrap();
    assert_eq!(matched[" vip-00Af "].print.code, " vip-00Af ");
}

#[test]
fn complete_qr_collides_globally_even_across_formats_or_retired_legacy_codes() {
    let registry = [LegacyRegistration {
        print: legacy("A1001"),
        status: LegacyStatus::Retired,
    }];
    let matched = reconcile_legacy(&registry, &[legacy("A1001")]).unwrap();
    let slices_a = [BatchSlice {
        id: "batch-a",
        quantity: 1,
    }];
    let slices_b = [BatchSlice {
        id: "batch-b",
        quantity: 1,
    }];
    let items = [
        OrderItem {
            qr: Some(QrFormat {
                prefix: "a1",
                digits: 3,
            }),
            allocated_codes: &["A1001"],
            ..simple_item("a", &slices_a)
        },
        OrderItem {
            qr: Some(QrFormat {
                prefix: "a",
                digits: 4,
            }),
            allocated_codes: &["A1001"],
            ..simple_item("b", &slices_b)
        },
    ];
    for item in &items {
        let order = confirmed(std::slice::from_ref(item));
        assert_eq!(
            plan_order(&order, |code| matched.contains_key(code)).unwrap_err(),
            BatchError::CodeAlreadyRegistered,
        );
        assert!(plan_order(&order, |_| false).is_ok());
    }
    assert_eq!(
        plan_order(&confirmed(&items), |_| false).unwrap_err(),
        BatchError::CodeAlreadyRegistered,
    );
}

#[test]
fn numbers_continue_600_400_and_repeat_only_across_items() {
    let slices = [
        BatchSlice {
            id: "a-1",
            quantity: 600,
        },
        BatchSlice {
            id: "a-2",
            quantity: 400,
        },
    ];
    let second = [BatchSlice {
        id: "b-1",
        quantity: 1,
    }];
    let items = [
        OrderItem {
            numbering: Some(Numbering {
                prefix: "vip",
                digits: 6,
                first: 1,
            }),
            quantity: 1000,
            ..simple_item("a", &slices)
        },
        OrderItem {
            numbering: Some(Numbering {
                prefix: "vip",
                digits: 6,
                first: 1,
            }),
            ..simple_item("b", &second)
        },
    ];
    let order = confirmed(&items);
    let plans = plan_order(&order, |_| false).unwrap();
    assert_eq!(plans, plan_order(&order, |_| false).unwrap());
    assert_eq!(
        plans[0].units()[0].sequence_number.as_deref(),
        Some("VIP000001")
    );
    assert_eq!(
        plans[0].units()[599].sequence_number.as_deref(),
        Some("VIP000600")
    );
    assert_eq!(
        plans[1].units()[0].sequence_number.as_deref(),
        Some("VIP000601")
    );
    assert_eq!(
        plans[1].units()[399].sequence_number.as_deref(),
        Some("VIP001000")
    );
    assert_eq!(
        plans[2].units()[0].sequence_number.as_deref(),
        Some("VIP000001")
    );
    assert_eq!(plans[1].units()[0].item_position, 601);
    assert_eq!(
        plans
            .iter()
            .flat_map(|batch| batch.units())
            .filter(|unit| unit.qr_uid.is_some())
            .count(),
        0
    );
}

#[test]
fn quantity_identity_prefix_digit_width_and_allocation_are_checked_before_writes() {
    let slices = [BatchSlice {
        id: "batch",
        quantity: 2,
    }];
    let validate = |numbering, qr, allocated_codes| {
        let items = [OrderItem {
            numbering,
            qr,
            allocated_codes,
            quantity: 2,
            ..simple_item("a", &slices)
        }];
        plan_order(&confirmed(&items), |_| false)
    };
    let valid = validate(
        Some(Numbering {
            prefix: "zY09",
            digits: 6,
            first: 999998,
        }),
        Some(QrFormat {
            prefix: "",
            digits: 10,
        }),
        &["0000000007", "9999999999"],
    )
    .unwrap();
    assert_eq!(
        valid[0].units()[1].sequence_number.as_deref(),
        Some("ZY09999999")
    );
    assert_eq!(valid[0].units()[0].qr_uid.as_deref(), Some("0000000007"));
    for (prefix, digits, first) in [
        ("VIP", 6, 999999),
        ("VIP", 6, u64::MAX),
        ("", 7, 0),
        ("", 0, 0),
        ("LONG5", 6, 1),
        ("é", 6, 1),
        ("=CMD", 6, 1),
        ("", 2, 99),
    ] {
        assert_eq!(
            validate(
                Some(Numbering {
                    prefix,
                    digits,
                    first
                }),
                None,
                &[],
            )
            .unwrap_err(),
            BatchError::InvalidNumberRange,
        );
    }
    for (prefix, digits, codes) in [
        ("", 11, &["00000000007", "99999999999"][..]),
        ("q", 1, &["Q7"][..]),
        ("q", 1, &[][..]),
        ("q", 1, &["q7", "Q8"][..]),
        ("q", 1, &["Q=", "Q8"][..]),
    ] {
        assert_eq!(
            validate(None, Some(QrFormat { prefix, digits }), codes).unwrap_err(),
            BatchError::InvalidQrAllocation,
        );
    }
    assert_eq!(
        validate(None, None, &["Q7", "Q8"]).unwrap_err(),
        BatchError::InvalidQrAllocation,
    );
    let items = [simple_item("a", &slices)];
    assert_eq!(
        plan_order(&confirmed(&items), |_| false).unwrap_err(),
        BatchError::InvalidQuantity
    );
    let zero_slices = [
        BatchSlice {
            id: "zero",
            quantity: 0,
        },
        BatchSlice {
            id: "one",
            quantity: 1,
        },
    ];
    let items = [simple_item("zero", &zero_slices)];
    assert_eq!(
        plan_order(&confirmed(&items), |_| false).unwrap_err(),
        BatchError::InvalidQuantity
    );
    let one = [BatchSlice {
        id: "one",
        quantity: 1,
    }];
    let items = [simple_item("a", &one), simple_item("b", &one)];
    assert_eq!(
        plan_order(&confirmed(&items), |_| false).unwrap_err(),
        BatchError::DuplicateIdentity
    );
    let items = [
        simple_item("a", &one),
        OrderItem {
            cancelled: true,
            ..simple_item("a", &[])
        },
    ];
    assert_eq!(
        plan_order(&confirmed(&items), |_| false).unwrap_err(),
        BatchError::DuplicateIdentity
    );
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CredentialStatus {
    Inactive,
    Revoked,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct FixtureStore {
    recorded_orders: HashSet<&'static str>,
    jobs: HashMap<String, Batch>,
    unit_positions: HashSet<(String, u32)>,
    credentials: HashMap<String, (String, u32, CredentialStatus)>,
}

impl FixtureStore {
    fn deliver(
        &mut self,
        order_id: &'static str,
        order: &Order<'_>,
        fail_after_first_batch: bool,
    ) -> Result<(), &'static str> {
        if !matches!(order.status, OrderStatus::Confirmed)
            || self.recorded_orders.contains(order_id)
        {
            return Ok(());
        }
        let batches = plan_order(order, |code| self.credentials.contains_key(code))
            .map_err(|_| "invalid order plan")?;
        let mut tx = self.clone();
        for batch in batches {
            for unit in batch.units() {
                if !tx
                    .unit_positions
                    .insert((batch.order_item_id.clone(), unit.item_position))
                {
                    return Err("duplicate unit identity");
                }
                if let Some(uid) = &unit.qr_uid {
                    tx.credentials.insert(
                        uid.clone(),
                        (
                            batch.order_item_id.clone(),
                            unit.item_position,
                            CredentialStatus::Inactive,
                        ),
                    );
                }
            }
            if tx.jobs.insert(batch.id.clone(), batch).is_some() {
                return Err("duplicate batch ID");
            }
            if fail_after_first_batch {
                return Err("injected failure before commit");
            }
        }
        tx.recorded_orders.insert(order_id);
        *self = tx;
        Ok(())
    }

    fn replay_studio(&self, order_linked: bool, code: &str) -> Result<(), &'static str> {
        accepts_legacy_write(order_linked, self.credentials.contains_key(code))
            .then_some(())
            .ok_or("Core is the issuer")
    }
}

#[test]
fn stale_confirmation_skips_cancelled_items_and_partial_failure_can_retry() {
    let qr = [BatchSlice {
        id: "qr",
        quantity: 1,
    }];
    let plain = [BatchSlice {
        id: "plain",
        quantity: 1,
    }];
    let items = [
        OrderItem {
            cancelled: true,
            ..simple_item("cancelled", &[])
        },
        OrderItem {
            qr: Some(QrFormat {
                prefix: "q",
                digits: 10,
            }),
            allocated_codes: &["Q0000000007"],
            ..simple_item("qr-item", &qr)
        },
        simple_item("plain-item", &plain),
    ];
    let mut store = FixtureStore::default();
    for status in [
        OrderStatus::PendingPayment,
        OrderStatus::Cancelled,
        OrderStatus::Completed,
    ] {
        store
            .deliver(
                "fixture-order",
                &Order {
                    status,
                    items: &items,
                },
                false,
            )
            .unwrap();
    }
    assert_eq!(store, FixtureStore::default());
    let order = confirmed(&items);
    assert_eq!(
        store.deliver("fixture-order", &order, true),
        Err("injected failure before commit")
    );
    assert_eq!(store, FixtureStore::default());
    store.deliver("fixture-order", &order, false).unwrap();
    assert_eq!(store.jobs.len(), 2);
    assert_eq!(store.unit_positions.len(), 2);
    assert_eq!(store.credentials.len(), 1);
    assert_eq!(
        store.credentials["Q0000000007"],
        ("qr-item".into(), 1, CredentialStatus::Inactive)
    );
    assert_eq!(store.jobs["plain"].units()[0].qr_uid, None);
    let committed = store.clone();
    store.deliver("fixture-order", &order, false).unwrap();
    assert_eq!(store, committed);

    // The authoritative cancellation path is outside this fixture's worker.
    store.credentials.get_mut("Q0000000007").unwrap().2 = CredentialStatus::Revoked;
    let revoked = store.clone();
    assert!(store.replay_studio(true, "Q0000000008").is_err());
    assert!(store.replay_studio(false, "Q0000000007").is_err());
    assert!(store.replay_studio(false, "vip-00Af").is_ok());
    store.deliver("fixture-order", &order, false).unwrap();
    assert_eq!(store, revoked);

    let another_qr = [BatchSlice {
        id: "another-batch",
        quantity: 1,
    }];
    let another = [OrderItem {
        qr: Some(QrFormat {
            prefix: "q",
            digits: 10,
        }),
        allocated_codes: &["Q0000000007"],
        ..simple_item("different-unit", &another_qr)
    }];
    assert_eq!(
        store.deliver("another-order", &confirmed(&another), false),
        Err("invalid order plan")
    );
    assert_eq!(store, revoked);
}

#[test]
fn confirmed_with_every_item_cancelled_leaves_no_delivery_marker() {
    let plan = [BatchSlice {
        id: "batch",
        quantity: 1,
    }];
    let cancelled = [OrderItem {
        cancelled: true,
        ..simple_item("item", &plan)
    }];
    let corrected = [simple_item("item", &plan)];
    let mut store = FixtureStore::default();
    assert_eq!(
        plan_order(&confirmed(&[]), |_| false),
        Err(BatchError::NoActiveItems)
    );
    assert_eq!(
        store.deliver("fixture-order", &confirmed(&cancelled), false),
        Err("invalid order plan"),
    );
    assert_eq!(store, FixtureStore::default());
    store
        .deliver("fixture-order", &confirmed(&corrected), false)
        .unwrap();
    assert_eq!(store.jobs.len(), 1);
}

#[test]
fn cross_order_duplicate_unit_position_rolls_back_even_without_qr() {
    let original = [BatchSlice {
        id: "original",
        quantity: 1,
    }];
    let unrelated = [BatchSlice {
        id: "unrelated",
        quantity: 1,
    }];
    let duplicate = [BatchSlice {
        id: "duplicate",
        quantity: 1,
    }];
    let mut store = FixtureStore::default();
    store
        .deliver(
            "first-order",
            &confirmed(&[simple_item("item", &original)]),
            false,
        )
        .unwrap();
    let committed = store.clone();
    let conflicting = [
        simple_item("new-item", &unrelated),
        simple_item("item", &duplicate),
    ];
    assert_eq!(
        store.deliver("second-order", &confirmed(&conflicting), false),
        Err("duplicate unit identity"),
    );
    assert_eq!(store, committed);
}

#[test]
fn export_v1_matches_synthetic_bytes_and_binds_approved_order_item() {
    let slices = [BatchSlice {
        id: "fixture-numbered-qr-a",
        quantity: 3,
    }];
    let items = [OrderItem {
        quantity: 3,
        numbering: Some(Numbering {
            prefix: "vip",
            digits: 6,
            first: 1,
        }),
        qr: Some(QrFormat {
            prefix: "q",
            digits: 10,
        }),
        allocated_codes: &["Q0000000007", "Q0000000070", "Q0000000001"],
        ..simple_item("fixture-item-a", &slices)
    }];
    let batches = plan_order(&confirmed(&items), |_| false).unwrap();
    let batch = &batches[0];
    let approved = approval("fixture-item-a");
    let (manifest, csv) = batch.export_v1(approved).unwrap();
    assert_eq!(
        csv,
        "row,sequence_number,qr_uid\n1,VIP000001,Q0000000007\n2,VIP000002,Q0000000070\n3,VIP000003,Q0000000001\n"
    );
    assert_eq!(
        serde_json::to_value(&manifest).unwrap(),
        json!({
            "exportVersion": 1,
            "batchId": "fixture-numbered-qr-a",
            "orderItemId": "fixture-item-a",
            "designRevision": "fixture-design-a-r1",
            "templateVersion": "fixture-template-v1",
            "artworkSha256": ARTWORK,
            "features": {"sequenceNumber": true, "qr": true},
            "quantity": 3,
            "csvSha256": "6b29f3c37ac0b6eb4c9f658ea0942bbf3fabd96dfb7b1b29c1bc259b200cbfa4"
        })
    );
    assert_eq!((manifest, csv), batch.export_v1(approved).unwrap());
    for invalid in [
        approval("another-item"),
        ApprovedArtwork {
            design_revision: " ",
            ..approved
        },
        ApprovedArtwork {
            template_version: "",
            ..approved
        },
        ApprovedArtwork {
            artwork_sha256: "bad",
            ..approved
        },
    ] {
        assert_eq!(batch.export_v1(invalid), Err(BatchError::InvalidArtwork));
    }
}

#[test]
#[ignore = "pass the F04-02 fixture directory in F0402_FIXTURES"]
fn matches_f04_02_studio_fixture() {
    let dir = PathBuf::from(env::var_os("F0402_FIXTURES").expect("F0402_FIXTURES"));
    let input: Value =
        serde_json::from_slice(&fs::read(dir.join("batches.json")).unwrap()).unwrap();
    let cases = input["batches"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for cases in cases.chunk_by(|a, b| a["manifest"]["orderItemId"] == b["manifest"]["orderItemId"])
    {
        let first = &cases[0];
        let first_manifest = &first["manifest"];
        let str_field = |value: &Value, field: &str| value[field].as_str().unwrap().to_owned();
        let id = str_field(first_manifest, "orderItemId");
        let batches: Vec<_> = cases
            .iter()
            .map(|case| BatchSlice {
                id: case["manifest"]["batchId"].as_str().unwrap(),
                quantity: case["manifest"]["quantity"]
                    .as_u64()
                    .unwrap()
                    .try_into()
                    .unwrap(),
            })
            .collect();
        let codes: Vec<_> = cases
            .iter()
            .flat_map(|case| case["units"].as_array().unwrap())
            .map(|unit| unit[2].as_str().unwrap())
            .filter(|code| !code.is_empty())
            .collect();
        let items = [OrderItem {
            quantity: batches.iter().map(|batch| batch.quantity).sum(),
            numbering: first["numbering"].as_object().map(|cfg| Numbering {
                prefix: cfg["prefix"].as_str().unwrap(),
                digits: cfg["digits"].as_u64().unwrap().try_into().unwrap(),
                first: cfg["first"].as_u64().unwrap(),
            }),
            qr: first["qr"].as_object().map(|cfg| QrFormat {
                prefix: cfg["prefix"].as_str().unwrap(),
                digits: cfg["digits"].as_u64().unwrap().try_into().unwrap(),
            }),
            allocated_codes: &codes,
            ..simple_item(&id, &batches)
        }];
        let plans = plan_order(&confirmed(&items), |_| false).unwrap();
        assert_eq!(plans.len(), cases.len());
        for (plan, expected) in plans.iter().zip(cases) {
            let expected_manifest = &expected["manifest"];
            let (manifest, csv) = plan
                .export_v1(ApprovedArtwork {
                    order_item_id: &id,
                    design_revision: expected_manifest["designRevision"].as_str().unwrap(),
                    template_version: expected_manifest["templateVersion"].as_str().unwrap(),
                    artwork_sha256: expected_manifest["artworkSha256"].as_str().unwrap(),
                })
                .unwrap();
            assert_eq!(serde_json::to_value(&manifest).unwrap(), *expected_manifest);
            assert_eq!(
                csv.as_bytes(),
                fs::read(dir.join(str_field(expected, "csv"))).unwrap()
            );
        }
    }
}
