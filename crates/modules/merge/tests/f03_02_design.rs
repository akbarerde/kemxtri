use std::io::Cursor;

use kemxtri_engine::inspect::inspect_pdf;
use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
use kemxtri_engine::text::{Font, FontFace};
use kemxtri_merge::design::{
    Access, Action, ArtworkRef, Decision, DesignError, DesignProof, DesignRevision, Fit, ItemScope,
    TemplateRevision,
};
use sha2::{Digest, Sha256};

#[path = "fixtures/design_proof.rs"]
mod design_proof;

use design_proof::fixture;

const TEST_TIME_MS: i64 = 1_796_428_800_000;

fn access(design: &DesignRevision, action: Action) -> Access {
    let actor_id = match action {
        Action::View | Action::Prepare | Action::Approve => "synthetic-owner",
        Action::TechnicalReview => "synthetic-reviewer",
        Action::OpenStudio => "synthetic-operator",
    };
    Access {
        scope: design.scope.clone(),
        actor_id: actor_id.into(),
        action,
    }
}

fn artwork(width_px: u32, height_px: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width_px, height_px);
    encoder.set_color(png::ColorType::Rgb);
    let mut image = encoder.write_header().unwrap();
    image
        .write_image_data(&[20, 40, 70].repeat((width_px * height_px) as usize))
        .unwrap();
    image.finish().unwrap();
    bytes
}

fn attach(design: &mut DesignRevision, bytes: &[u8]) {
    design.artwork = Some(ArtworkRef {
        asset_id: "synthetic-private-object".into(),
        sha256: Sha256::digest(bytes).into(),
        fit: Fit::Exact,
    });
}

fn decisions(proof: &DesignProof, design: &DesignRevision) -> (Decision, Decision) {
    let organizer = access(design, Action::Approve);
    let reviewer = access(design, Action::TechnicalReview);
    let (binding, _) = proof.preview(&organizer).unwrap();
    (
        proof.decide(&organizer, binding, TEST_TIME_MS).unwrap(),
        proof.decide(&reviewer, binding, TEST_TIME_MS + 1).unwrap(),
    )
}

#[test]
fn organizer_preview_and_studio_pdf_have_the_same_pixels_and_print_size() {
    let (mut design, template) = fixture();
    let bytes = artwork(45, 4);
    attach(&mut design, &bytes);
    let organizer = access(&design, Action::Approve);
    let studio = access(&design, Action::OpenStudio);
    let prepare = access(&design, Action::Prepare);
    let proof = design
        .render_proof(&prepare, &template, Some(bytes.clone()))
        .unwrap();
    let storage = proof.artifacts_for_storage(&prepare).unwrap();
    let reviewer = access(&design, Action::TechnicalReview);
    let restored = DesignProof::restore(
        &reviewer,
        storage.binding.clone(),
        storage.png.to_vec(),
        storage.pdf.to_vec(),
    )
    .unwrap();
    let (review_binding, review_pdf) = restored.review_sample_pdf(&reviewer).unwrap();
    assert_eq!(review_binding, storage.binding);
    assert_eq!(review_pdf, storage.pdf);
    let (binding, png) = restored.preview(&organizer).unwrap();
    let (approval, review) = decisions(&proof, &design);
    let checked_out = proof.checkout_binding(&organizer, &approval).unwrap();
    let pdf = proof
        .studio_sample_pdf(&studio, checked_out, &approval, &review)
        .unwrap();
    assert_eq!(
        restored
            .studio_sample_pdf(&studio, checked_out, &approval, &review)
            .unwrap(),
        pdf
    );
    let asset_sha: [u8; 32] = Sha256::digest(&bytes).into();
    let png_sha: [u8; 32] = Sha256::digest(png).into();
    let pdf_sha: [u8; 32] = Sha256::digest(pdf).into();
    assert_eq!(binding.asset_sha256, Some(asset_sha));
    assert_eq!(binding.preview_sha256, png_sha);
    assert_eq!(binding.pdf_sha256, pdf_sha);
    let page = inspect_pdf(pdf).unwrap();
    assert_eq!(page.page_count, 1);
    assert!((page.trim_width_mm - 225.0).abs() < 0.01);
    assert!((page.trim_height_mm - 20.0).abs() < 0.01);
    let raster = HayroRasterizer.render_png(pdf, 0, 1200).unwrap();
    assert_eq!((raster.width_px, raster.height_px), (1200, 107));
    assert_eq!(raster.png, png);

    let mut decoder = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
    let image = decoder.next_frame(&mut pixels).unwrap();
    let pixel = |x: f64, y: f64| {
        let stride = image.color_type.samples();
        let x = (x * 1200.0 / 225.0).round() as usize;
        let y = (y * 1200.0 / 225.0).round() as usize;
        let offset = y * image.line_size + x * stride;
        &pixels[offset..offset + 3]
    };
    assert!(pixel(180.0, 6.0).iter().all(|c| *c < 150));
    assert!(pixel(184.0, 6.0).iter().all(|c| *c > 235));
    assert!(pixel(185.3, 4.3).iter().all(|c| *c < 100));
    println!(
        "asset SHA-256 {asset_sha:02x?}, PNG SHA-256 {png_sha:02x?}, PDF SHA-256 {pdf_sha:02x?}"
    );
}

#[test]
fn frozen_checkout_proof_survives_catalog_change_and_new_qr_position_needs_both_decisions() {
    let (mut design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    let studio = access(&design, Action::OpenStudio);
    let first = design.render_proof(&organizer, &template, None).unwrap();
    let (old_approval, old_review) = decisions(&first, &design);
    let frozen = first
        .checkout_binding(&organizer, &old_approval)
        .unwrap()
        .clone();
    let old_pdf = first
        .studio_sample_pdf(&studio, &frozen, &old_approval, &old_review)
        .unwrap();

    let mut latest_template = template.clone();
    latest_template.revision_id = "paper-art/digital-r2".into();
    latest_template.qr_zone.x_mm += 1.0;
    assert!(matches!(
        design.render_proof(&studio, &latest_template, None),
        Err(DesignError::Revision)
    ));
    assert_eq!(
        design
            .render_proof(&studio, &template, None)
            .unwrap()
            .studio_sample_pdf(&studio, &frozen, &old_approval, &old_review)
            .unwrap(),
        old_pdf
    );

    design.template_revision_id = latest_template.revision_id.clone();
    design.revision_id = "design-r2".into();
    design.qr.as_mut().unwrap().x_mm += 1.0;
    let second = design
        .render_proof(&studio, &latest_template, None)
        .unwrap();
    let (updated, _) = second.preview(&organizer).unwrap();
    assert_ne!(frozen.preview_sha256, updated.preview_sha256);
    assert!(matches!(
        second.decide(&organizer, &frozen, TEST_TIME_MS + 2),
        Err(DesignError::Revision)
    ));
    assert!(matches!(
        second.studio_sample_pdf(&studio, updated, &old_approval, &old_review),
        Err(DesignError::ApprovalRequired)
    ));
    let new_approval = second
        .decide(&organizer, updated, TEST_TIME_MS + 2)
        .unwrap();
    assert!(matches!(
        second.studio_sample_pdf(&studio, updated, &new_approval, &old_review),
        Err(DesignError::ReviewRequired)
    ));
    let new_review = second
        .decide(
            &access(&design, Action::TechnicalReview),
            updated,
            TEST_TIME_MS + 3,
        )
        .unwrap();
    let revised_pdf = second
        .studio_sample_pdf(&studio, updated, &new_approval, &new_review)
        .unwrap();
    assert_ne!(old_pdf, revised_pdf);
    assert!(
        first
            .studio_sample_pdf(&studio, &frozen, &old_approval, &old_review)
            .is_ok()
    );
}

#[test]
fn scope_role_and_proof_hashes_are_checked() {
    let (design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    let viewer = access(&design, Action::View);
    let studio = access(&design, Action::OpenStudio);
    let proof = design.render_proof(&organizer, &template, None).unwrap();
    let (binding, png) = proof.preview(&organizer).unwrap();
    let (approval, review) = decisions(&proof, &design);
    let pdf = proof
        .studio_sample_pdf(&studio, binding, &approval, &review)
        .unwrap();
    assert!(matches!(
        proof.decide(&viewer, binding, TEST_TIME_MS),
        Err(DesignError::Forbidden)
    ));
    assert!(matches!(
        proof.artifacts_for_storage(&viewer),
        Err(DesignError::Forbidden)
    ));
    assert!(matches!(
        proof.review_sample_pdf(&studio),
        Err(DesignError::Forbidden)
    ));
    assert!(matches!(
        proof.checkout_binding(&studio, &approval),
        Err(DesignError::Forbidden)
    ));
    assert!(matches!(
        proof.studio_sample_pdf(&organizer, binding, &approval, &review),
        Err(DesignError::Forbidden)
    ));
    assert!(matches!(
        proof.checkout_binding(&organizer, &review),
        Err(DesignError::ApprovalRequired)
    ));
    assert!(matches!(
        DesignProof::restore(&studio, binding.clone(), png.to_vec(), png.to_vec()),
        Err(DesignError::Revision)
    ));
    assert!(matches!(
        DesignProof::restore(&studio, binding.clone(), pdf.to_vec(), pdf.to_vec()),
        Err(DesignError::Revision)
    ));

    for scope in [
        ItemScope {
            organizer_id: "other".into(),
            ..design.scope.clone()
        },
        ItemScope {
            activity_id: "other".into(),
            ..design.scope.clone()
        },
        ItemScope {
            item_id: "other".into(),
            ..design.scope.clone()
        },
    ] {
        let outsider = Access {
            scope,
            ..access(&design, Action::OpenStudio)
        };
        assert!(matches!(
            design.render_proof(&outsider, &template, None),
            Err(DesignError::Forbidden)
        ));
        assert!(matches!(
            proof.preview(&outsider),
            Err(DesignError::Forbidden)
        ));
        let foreign_prepare = Access {
            scope: outsider.scope.clone(),
            ..access(&design, Action::Prepare)
        };
        let foreign_reviewer = Access {
            scope: outsider.scope.clone(),
            ..access(&design, Action::TechnicalReview)
        };
        assert!(matches!(
            proof.artifacts_for_storage(&foreign_prepare),
            Err(DesignError::Forbidden)
        ));
        assert!(matches!(
            proof.review_sample_pdf(&foreign_reviewer),
            Err(DesignError::Forbidden)
        ));
        assert!(matches!(
            DesignProof::restore(&outsider, binding.clone(), png.to_vec(), pdf.to_vec()),
            Err(DesignError::Forbidden)
        ));
        assert!(matches!(
            proof.studio_sample_pdf(&outsider, binding, &approval, &review),
            Err(DesignError::Forbidden)
        ));
    }
}

#[test]
fn validates_printed_number_and_qr_capacity_without_allocating_uids() {
    let (mut design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    assert!(design.render_proof(&organizer, &template, None).is_ok());
    design.quantity = 32;
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Capacity)
    ));
    design.quantity = 31;
    design.qr.as_mut().unwrap().uid_digits = 1;
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Capacity)
    ));
    design.qr.as_mut().unwrap().uid_digits = 11;
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Capacity)
    ));
    design.qr.as_mut().unwrap().uid_digits = 10;
    design.number.as_mut().unwrap().digits = 7;
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Capacity)
    ));
    design.number.as_mut().unwrap().digits = 6;
    design.number.as_mut().unwrap().prefix = "å".into();
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Prefix)
    ));
}

#[test]
fn preflight_checks_the_ink_of_later_numbers_in_the_range() {
    let (mut design, template) = fixture();
    let prepare = access(&design, Action::Prepare);
    let number = design.number.as_mut().unwrap();
    number.prefix.clear();
    number.start_from = 111_111;
    number.rect.height_mm = Font::get(FontFace::GeistMonoBold).cap_height_mm(number.size_pt);
    design.quantity = 1;
    assert!(design.render_proof(&prepare, &template, None).is_ok());
    design.quantity = 2;
    assert!(matches!(
        design.render_proof(&prepare, &template, None),
        Err(DesignError::NumberZone)
    ));
}

#[test]
fn validates_feature_combination_font_print_zones_and_quiet_zone() {
    let (design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    let mut changed = design.clone();
    changed.qr = None;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::Features)
    ));
    changed.number = None;
    assert!(changed.render_proof(&organizer, &template, None).is_ok());
    changed = design.clone();
    changed.number.as_mut().unwrap().size_pt = 4.0;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::NumberZone)
    ));
    changed.number.as_mut().unwrap().size_pt = 6.0;
    changed.number.as_mut().unwrap().rect.width_mm = 2.0;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::NumberZone)
    ));
    changed = design.clone();
    let number = changed.number.as_mut().unwrap();
    number.prefix = "Q".into();
    number.rect.height_mm = Font::get(FontFace::GeistMonoBold).cap_height_mm(number.size_pt);
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::NumberZone)
    ));
    changed = design.clone();
    let qr = changed.qr.as_mut().unwrap();
    qr.size_mm = 10.0;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::QrZone)
    ));
    let qr = changed.qr.as_mut().unwrap();
    qr.size_mm = 12.0;
    qr.y_mm = 2.0;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::QrZone)
    ));
    let qr = changed.qr.as_mut().unwrap();
    qr.y_mm = 4.0;
    qr.rgb = [255, 255, 255];
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::QrZone)
    ));
    // 4.74:1 against display white, below 4.5:1 after the print profile.
    changed.qr.as_mut().unwrap().rgb = [115, 115, 115];
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::QrZone)
    ));
    changed = design;
    changed.qr.as_mut().unwrap().x_mm = f64::NAN;
    assert!(matches!(
        changed.render_proof(&organizer, &template, None),
        Err(DesignError::QrZone)
    ));
    let unsafe_template = TemplateRevision {
        bleed_mm: 1.0,
        ..template
    };
    assert!(matches!(
        changed.render_proof(&organizer, &unsafe_template, None),
        Err(DesignError::Template)
    ));
}

#[test]
fn artwork_must_match_the_reference_and_pass_studio_file_checks() {
    let (mut design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    let bytes = artwork(45, 4);
    attach(&mut design, &bytes);
    assert!(matches!(
        design.render_proof(&organizer, &template, None),
        Err(DesignError::Artwork)
    ));
    assert!(matches!(
        design.render_proof(&organizer, &template, Some(vec![0])),
        Err(DesignError::Artwork)
    ));
    let unsupported = vec![0];
    attach(&mut design, &unsupported);
    assert!(matches!(
        design.render_proof(&organizer, &template, Some(unsupported)),
        Err(DesignError::Artwork)
    ));
    let oversized = vec![0; 5 * 1024 * 1024 + 1];
    attach(&mut design, &oversized);
    assert!(matches!(
        design.render_proof(&organizer, &template, Some(oversized)),
        Err(DesignError::Artwork)
    ));
}

#[test]
fn near_exact_artwork_uses_the_same_placement_as_legacy_studio() {
    let (mut design, template) = fixture();
    let prepare = access(&design, Action::Prepare);
    let bytes = artwork(451, 40);
    attach(&mut design, &bytes);
    let exact = design
        .render_proof(&prepare, &template, Some(bytes.clone()))
        .unwrap();
    let original = exact.artifacts_for_storage(&prepare).unwrap();
    for fit in [Fit::Fit, Fit::Fill] {
        design.artwork.as_mut().unwrap().fit = fit;
        let proof = design
            .render_proof(&prepare, &template, Some(bytes.clone()))
            .unwrap();
        let resolved = proof.artifacts_for_storage(&prepare).unwrap();
        assert_eq!(resolved.binding, original.binding);
        assert_eq!(resolved.pdf, original.pdf);
    }
}

#[test]
fn canonical_prefix_and_decisions_round_trip() {
    let (mut design, template) = fixture();
    let organizer = access(&design, Action::Approve);
    let proof = design.render_proof(&organizer, &template, None).unwrap();
    let (approval, _) = decisions(&proof, &design);
    let stored = serde_json::to_vec(&approval).unwrap();
    let restored = serde_json::from_slice::<Decision>(&stored).unwrap();
    let (previous, _) = proof.preview(&organizer).unwrap();
    assert_eq!(
        proof.checkout_binding(&organizer, &restored).unwrap(),
        previous
    );

    design.number.as_mut().unwrap().prefix = "KX".into();
    design.qr.as_mut().unwrap().prefix = "KX".into();
    let canonical = design.render_proof(&organizer, &template, None).unwrap();
    assert_eq!(canonical.preview(&organizer).unwrap().0, previous);
}
