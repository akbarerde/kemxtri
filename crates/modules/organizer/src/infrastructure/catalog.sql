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

CREATE TABLE catalog.print_template_revisions (
    variant_id TEXT NOT NULL REFERENCES catalog.product_variants (id),
    revision INT NOT NULL CHECK (revision > 0),
    PRIMARY KEY (variant_id, revision)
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
    PRIMARY KEY (variant_id, revision, feature_combination, closure_side, printer_profile),
    FOREIGN KEY (variant_id, revision) REFERENCES catalog.print_template_revisions (variant_id, revision)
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

INSERT INTO catalog.print_template_revisions (variant_id, revision)
    SELECT id, current_template_revision FROM catalog.product_variants;
