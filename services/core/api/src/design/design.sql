-- F03-02: shared design revisions, private proof objects and per-revision decisions.
--
-- A revision, its objects and its decisions never change once written. Every
-- stored hash is recomputed by PostgreSQL, so a row cannot name bytes it does
-- not hold. A catalog change later cannot reach a stored revision because the
-- template it used is kept inside the revision itself.
CREATE SCHEMA IF NOT EXISTS wristbands;

-- One design per order item. `id` is the item id that checkout will reference.
CREATE TABLE wristbands.designs (
    id UUID PRIMARY KEY,
    organizer_id UUID NOT NULL,
    activity_id UUID NOT NULL,
    variant_id TEXT NOT NULL REFERENCES catalog.product_variants (id),
    created_by TEXT NOT NULL CHECK (created_by <> ''),
    created_at_ms BIGINT NOT NULL CHECK (created_at_ms > 0)
);
CREATE INDEX designs_by_activity ON wristbands.designs (organizer_id, activity_id);

-- Private object storage for development: bytes stay in PostgreSQL and are
-- only ever returned through an authorized route. Production object storage
-- replaces this table behind the same hashes.
CREATE TABLE wristbands.design_objects (
    design_id UUID NOT NULL REFERENCES wristbands.designs (id),
    sha256 BYTEA NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('artwork', 'preview', 'sample_pdf')),
    media_type TEXT NOT NULL CHECK (media_type IN ('image/png', 'image/jpeg', 'application/pdf')),
    bytes BYTEA NOT NULL CHECK (octet_length(bytes) BETWEEN 1 AND 16777216),
    created_at_ms BIGINT NOT NULL CHECK (created_at_ms > 0),
    PRIMARY KEY (design_id, sha256),
    CHECK (sha256 = sha256(bytes))
);

CREATE TABLE wristbands.design_revisions (
    id UUID PRIMARY KEY,
    design_id UUID NOT NULL REFERENCES wristbands.designs (id),
    seq INT NOT NULL CHECK (seq > 0),
    -- The exact JSON the proof hashed, so a reader can verify it byte for byte.
    design_document BYTEA NOT NULL,
    design_sha256 BYTEA NOT NULL,
    -- The template as it was when this revision was drawn. Later catalog
    -- revisions do not change it.
    template_document BYTEA NOT NULL,
    template_sha256 BYTEA NOT NULL,
    template_variant_id TEXT NOT NULL,
    template_revision INT NOT NULL,
    template_calibration TEXT NOT NULL CHECK (template_calibration IN ('assumed', 'calibrated')),
    asset_sha256 BYTEA,
    preview_sha256 BYTEA NOT NULL,
    pdf_sha256 BYTEA NOT NULL,
    created_by TEXT NOT NULL CHECK (created_by <> ''),
    created_at_ms BIGINT NOT NULL CHECK (created_at_ms > 0),
    UNIQUE (design_id, seq),
    UNIQUE (id, design_id),
    CHECK (design_sha256 = sha256(design_document)),
    CHECK (template_sha256 = sha256(template_document)),
    FOREIGN KEY (design_id, asset_sha256) REFERENCES wristbands.design_objects (design_id, sha256),
    FOREIGN KEY (design_id, preview_sha256) REFERENCES wristbands.design_objects (design_id, sha256),
    FOREIGN KEY (design_id, pdf_sha256) REFERENCES wristbands.design_objects (design_id, sha256),
    FOREIGN KEY (template_variant_id, template_revision)
        REFERENCES catalog.print_template_revisions (variant_id, revision)
);

-- One positive decision per kind and revision. A change that shows in print
-- is a new revision, which starts without decisions.
CREATE TABLE wristbands.design_decisions (
    id UUID PRIMARY KEY,
    revision_id UUID NOT NULL REFERENCES wristbands.design_revisions (id),
    kind TEXT NOT NULL CHECK (kind IN ('organizer_approval', 'studio_review')),
    actor_id TEXT NOT NULL CHECK (actor_id <> ''),
    decided_at_ms BIGINT NOT NULL CHECK (decided_at_ms > 0),
    decision JSONB NOT NULL CHECK (jsonb_typeof(decision) = 'object'),
    UNIQUE (revision_id, kind)
);

CREATE FUNCTION wristbands.reject_design_change() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'wristbands design records are append-only' USING ERRCODE = '55000';
END
$$;

CREATE TRIGGER designs_append_only BEFORE UPDATE OR DELETE ON wristbands.designs
    FOR EACH ROW EXECUTE FUNCTION wristbands.reject_design_change();
CREATE TRIGGER design_objects_append_only BEFORE UPDATE OR DELETE ON wristbands.design_objects
    FOR EACH ROW EXECUTE FUNCTION wristbands.reject_design_change();
CREATE TRIGGER design_revisions_append_only BEFORE UPDATE OR DELETE ON wristbands.design_revisions
    FOR EACH ROW EXECUTE FUNCTION wristbands.reject_design_change();
CREATE TRIGGER design_decisions_append_only BEFORE UPDATE OR DELETE ON wristbands.design_decisions
    FOR EACH ROW EXECUTE FUNCTION wristbands.reject_design_change();
