use std::collections::HashSet;

use kemxtri_production::DecimalNumberFormat;

#[test]
fn normalizes_only_valid_new_prefixes() {
    let empty_prefix = DecimalNumberFormat::qr_uid("", 1).unwrap();
    assert_eq!(empty_prefix.code(0).as_deref(), Some("0"));
    let four_characters = DecimalNumberFormat::qr_uid("a1z9", 3).unwrap();
    assert_eq!(four_characters.code(7).as_deref(), Some("A1Z9007"));

    for prefix in ["ABCDE", "A-1", " A", "é", "Ａ", "A\n"] {
        assert!(DecimalNumberFormat::qr_uid(prefix, 2).is_none());
        assert!(DecimalNumberFormat::printed_number(prefix, 2).is_none());
    }
}

#[test]
fn validates_width_and_preserves_leading_zeroes() {
    let printed = DecimalNumberFormat::printed_number("vip", 6).unwrap();
    assert_eq!(printed.code(1).as_deref(), Some("VIP000001"));
    assert_eq!(printed.last_number(1, 600), Some(600));
    assert_eq!(printed.last_number(601, 400), Some(1000));
    assert_eq!(printed.last_number(999_999, 1), Some(999_999));
    assert_eq!(printed.last_number(999_999, 2), None);
    assert_eq!(printed.last_number(1, 0), None);
    assert_eq!(printed.last_number(u64::MAX, 2), None);
    assert_eq!(printed.code(1_000_000), None);
    for digits in [0, 7] {
        assert!(DecimalNumberFormat::printed_number("", digits).is_none());
    }

    let uid = DecimalNumberFormat::qr_uid("q", 10).unwrap();
    assert_eq!(uid.code(7).as_deref(), Some("Q0000000007"));
    assert_eq!(uid.code(9_999_999_999).as_deref(), Some("Q9999999999"));
    assert_eq!(uid.code(10_000_000_000), None);
    for digits in [0, 11] {
        assert!(DecimalNumberFormat::qr_uid("", digits).is_none());
    }
}

#[test]
fn detects_collision_across_prefixes_and_widths() {
    let first_space = DecimalNumberFormat::qr_uid("a1", 3).unwrap();
    let second_space = DecimalNumberFormat::qr_uid("a", 4).unwrap();
    let first_code = first_space.code(1).unwrap();
    let second_code = second_space.code(1001).unwrap();

    assert_eq!(first_code, "A1001");
    assert_eq!(first_code, second_code);
    assert!(first_space.contains_code(&second_code));
    assert!(second_space.contains_code(&first_code));
}

#[test]
fn counts_distinct_exact_codes_from_hub_studio_and_print_history() {
    let fixture = include_str!("fixtures/legacy-studio-codes.tsv");
    let evidence: Vec<_> = fixture
        .lines()
        .map(|line| {
            let (source, rest) = line.split_once('\t').unwrap();
            let (wristband, code) = rest.split_once('\t').unwrap();
            (source, wristband, code)
        })
        .collect();
    let hub: HashSet<_> = evidence
        .iter()
        .filter_map(|&(source, wristband, code)| {
            source.starts_with("hub_").then_some((wristband, code))
        })
        .collect();
    let missing_from_hub: HashSet<_> = evidence
        .iter()
        .filter_map(|&(source, wristband, code)| {
            (!source.starts_with("hub_") && !hub.contains(&(wristband, code)))
                .then_some((wristband, code))
        })
        .collect();
    assert_eq!(
        missing_from_hub,
        HashSet::from([
            ("wristband-02", "A1002"),
            ("wristband-03", "A1003"),
            ("wristband-04", "a1004"),
            ("wristband-06", "Q0000000007"),
            ("wristband-07", "0007"),
            ("wristband-08", "A1001"),
        ])
    );

    // Codes are compared in capitals: `a1004` blocks `A1004`, while the stored text stays as printed.
    let used: HashSet<_> = evidence
        .iter()
        .map(|&(_, _, code)| code.to_ascii_uppercase())
        .collect();
    for (prefix, digits, available) in [
        ("a1", 3, 995),
        ("a", 4, 9995),
        ("q", 10, 9_999_999_999),
        ("", 4, 9_999),
    ] {
        let space = DecimalNumberFormat::qr_uid(prefix, digits).unwrap();
        let blocked = used.iter().filter(|code| space.contains_code(code)).count() as u64;
        assert_eq!(space.capacity() - blocked, available);
    }
    assert!(used.contains("A1004"));
    assert!(used.contains("VIP-00AF"));
    assert!(!used.contains("VIP00AF"));
}
