use kemxtri_merge::design::{
    DesignRevision, Features, ItemScope, NumberLayer, QrLayer, RectMm, TemplateRevision,
};

fn rect(x_mm: f64, y_mm: f64, width_mm: f64, height_mm: f64) -> RectMm {
    RectMm {
        x_mm,
        y_mm,
        width_mm,
        height_mm,
    }
}

pub fn fixture() -> (DesignRevision, TemplateRevision) {
    let template = TemplateRevision {
        template_id: "paper-art".into(),
        revision_id: "paper-art/digital-r1".into(),
        width_mm: 225.0,
        height_mm: 20.0,
        bleed_mm: 0.0,
        safe_area: rect(12.0, 1.0, 205.0, 18.0),
        number_zone: rect(120.0, 2.0, 48.0, 16.0),
        qr_zone: rect(176.0, 1.0, 30.0, 18.0),
        allowed_features: Vec::from([
            Features {
                number: false,
                qr: false,
            },
            Features {
                number: true,
                qr: true,
            },
        ]),
        min_font_pt: 5.0,
        min_qr_module_mm: 0.5,
        min_qr_contrast: 4.5,
    };
    let design = DesignRevision {
        version: 1,
        scope: ItemScope {
            organizer_id: "synthetic-organizer".into(),
            activity_id: "synthetic-activity".into(),
            item_id: "synthetic-item".into(),
        },
        revision_id: "design-r1".into(),
        template_revision_id: template.revision_id.clone(),
        quantity: 31,
        artwork: None,
        number: Some(NumberLayer {
            prefix: "kx".into(),
            start_from: 999_969,
            digits: 6,
            rect: rect(124.0, 6.0, 28.0, 8.0),
            size_pt: 6.0,
            rgb: [220, 235, 250],
        }),
        qr: Some(QrLayer {
            prefix: "kx".into(),
            uid_digits: 10,
            x_mm: 185.0,
            y_mm: 4.0,
            size_mm: 12.0,
            rgb: [0, 0, 0],
        }),
    };
    (design, template)
}
