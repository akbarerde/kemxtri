-- Legacy prices remain owned by organizer. Catalog approvals bind to the
-- exact source payload and its audit generation.
CREATE TABLE catalog.product_variants (
    id TEXT PRIMARY KEY,
    material TEXT NOT NULL,
    family TEXT NOT NULL CHECK (family IN ('paper', 'fabric')),
    current_template_revision INT NOT NULL CHECK (current_template_revision > 0),
    is_available BOOLEAN NOT NULL DEFAULT false,
    approved_price JSONB CHECK (jsonb_typeof(approved_price) = 'object'),
    approved_price_generation BIGINT CHECK (approved_price_generation >= 0),
    CHECK ((approved_price IS NULL) = (approved_price_generation IS NULL))
);

-- Layout parameters per template revision. Initial values are legacy Studio
-- assumptions (see docs/F03-01-CATALOG-AND-PRINT.md) and stay 'assumed' until
-- O-06 measurements on the production printer and material are recorded.
-- NULL means "not yet known" (for example fabric media geometry).
CREATE TABLE catalog.print_template_revisions (
    variant_id TEXT NOT NULL REFERENCES catalog.product_variants (id),
    revision INT NOT NULL CHECK (revision > 0),
    calibration TEXT NOT NULL DEFAULT 'assumed' CHECK (calibration IN ('assumed', 'calibrated')),
    evidence_ref TEXT CHECK (evidence_ref IS NULL OR btrim(evidence_ref) <> ''),
    print_area_width_mm DOUBLE PRECISION CHECK (print_area_width_mm > 0),
    print_area_height_mm DOUBLE PRECISION CHECK (print_area_height_mm > 0),
    slot_width_mm DOUBLE PRECISION CHECK (slot_width_mm > 0),
    slot_height_mm DOUBLE PRECISION CHECK (slot_height_mm > 0),
    slots_per_sheet INT CHECK (slots_per_sheet > 0),
    bleed_mm DOUBLE PRECISION CHECK (bleed_mm >= 0),
    trim_tolerance_mm DOUBLE PRECISION CHECK (trim_tolerance_mm > 0),
    font_min_pt DOUBLE PRECISION CHECK (font_min_pt > 0),
    qr_min_module_mm DOUBLE PRECISION CHECK (qr_min_module_mm > 0),
    upload_formats TEXT[] NOT NULL CHECK (cardinality(upload_formats) > 0),
    upload_max_bytes BIGINT CHECK (upload_max_bytes > 0),
    PRIMARY KEY (variant_id, revision),
    UNIQUE (variant_id, revision, calibration),
    CHECK (calibration = 'assumed' OR (
        evidence_ref IS NOT NULL AND print_area_width_mm IS NOT NULL
        AND print_area_height_mm IS NOT NULL AND slot_width_mm IS NOT NULL
        AND slot_height_mm IS NOT NULL AND slots_per_sheet IS NOT NULL
        AND bleed_mm IS NOT NULL AND trim_tolerance_mm IS NOT NULL
        AND font_min_pt IS NOT NULL AND qr_min_module_mm IS NOT NULL
        AND upload_max_bytes IS NOT NULL))
);

CREATE TABLE catalog.print_template_approvals (
    variant_id TEXT NOT NULL,
    revision INT NOT NULL,
    feature_combination TEXT NOT NULL
        CHECK (feature_combination IN ('plain', 'number', 'qr', 'qr_number')),
    closure_side TEXT NOT NULL CHECK (closure_side IN ('left', 'right')),
    printer_profile TEXT NOT NULL CHECK (printer_profile <> '' AND printer_profile = btrim(printer_profile)),
    evidence_ref TEXT NOT NULL CHECK (btrim(evidence_ref) <> ''),
    parameters JSONB NOT NULL CHECK (jsonb_typeof(parameters) = 'object' AND parameters <> '{}'::jsonb),
    -- A scope can only be approved on a revision whose parameters are calibrated,
    -- and such a revision cannot be demoted while approvals depend on it.
    revision_calibration TEXT NOT NULL DEFAULT 'calibrated' CHECK (revision_calibration = 'calibrated'),
    PRIMARY KEY (variant_id, revision, feature_combination, closure_side, printer_profile),
    FOREIGN KEY (variant_id, revision, revision_calibration)
        REFERENCES catalog.print_template_revisions (variant_id, revision, calibration)
);

ALTER TABLE catalog.product_variants ADD FOREIGN KEY (id, current_template_revision)
    REFERENCES catalog.print_template_revisions (variant_id, revision) DEFERRABLE INITIALLY DEFERRED;

INSERT INTO catalog.product_variants (id, material, family, current_template_revision) VALUES
    ('paper-art', 'Art Paper', 'paper', 1),
    ('paper-lmo', 'LMO', 'paper', 1),
    ('paper-tyvek', 'Tyvek', 'paper', 1),
    ('fabric-polyester', 'Polyester', 'fabric', 1),
    ('fabric-satin', 'Satin', 'fabric', 1),
    ('fabric-tissue', 'Tissue', 'fabric', 1);

-- Legacy Studio values: 455 x 315 mm sheet of 2 x 15 slots (225 x 20 mm), no bleed,
-- 0.01 mm digital PDF trim tolerance, 5 pt text, 0.5 mm QR module, PNG/JPEG/PDF up to 5 MiB.
-- Fabric media geometry is unknown until Production names the roll or sheet process.
INSERT INTO catalog.print_template_revisions
    (variant_id, revision, print_area_width_mm, print_area_height_mm, slot_width_mm, slot_height_mm,
     slots_per_sheet, bleed_mm, trim_tolerance_mm, font_min_pt, qr_min_module_mm, upload_formats, upload_max_bytes)
    SELECT id, current_template_revision,
           CASE WHEN family = 'paper' THEN 455 END, CASE WHEN family = 'paper' THEN 315 END,
           CASE WHEN family = 'paper' THEN 225 END, CASE WHEN family = 'paper' THEN 20 END,
           CASE WHEN family = 'paper' THEN 30 END,
           CASE WHEN family = 'paper' THEN 0 END, 0.01, 5, 0.5,
           ARRAY['png', 'jpeg', 'pdf'], 5242880
    FROM catalog.product_variants;
