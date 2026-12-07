-- F02-05: private Activity drafts, publication, schedule, media and ticket-type drafts.
--
-- `activities.activities` and its organizer FK come from the Hub data migration. A row is
-- always one organizer's Activity: every statement below keys on the pair
-- (organizer_id, id), so a lookup through another organizer finds nothing.

ALTER TABLE activities.activities
    ADD COLUMN status TEXT NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'PUBLISHED', 'COMPLETED', 'ARCHIVED', 'CANCELLED')),
    ADD COLUMN visibility TEXT NOT NULL DEFAULT 'PRIVATE'
        CHECK (visibility IN ('PRIVATE', 'PUBLIC')),
    ADD COLUMN name TEXT NOT NULL DEFAULT '' CHECK (char_length(name) <= 120),
    ADD COLUMN description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 4000),
    ADD COLUMN location TEXT NOT NULL DEFAULT '' CHECK (char_length(location) <= 240),
    ADD COLUMN venue TEXT NOT NULL DEFAULT '' CHECK (char_length(venue) <= 240),
    ADD COLUMN scheduled_start_at TIMESTAMPTZ,
    ADD COLUMN scheduled_end_at TIMESTAMPTZ,
    ADD COLUMN time_zone TEXT CHECK (char_length(btrim(time_zone)) BETWEEN 1 AND 128),
    ADD COLUMN published_at TIMESTAMPTZ,
    ADD COLUMN published_by TEXT,
    ADD COLUMN created_by TEXT,
    ADD COLUMN created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    ADD COLUMN revision BIGINT NOT NULL DEFAULT 1 CHECK (revision > 0),
    -- A draft is never public.
    ADD CONSTRAINT activity_draft_private CHECK (status <> 'DRAFT' OR visibility = 'PRIVATE'),
    -- Anything past the draft has a name, a start and a named zone.
    ADD CONSTRAINT activity_published_complete CHECK (
        status = 'DRAFT' OR (
            name ~ '[^[:space:]]'
            AND scheduled_start_at IS NOT NULL
            AND time_zone IS NOT NULL
            AND published_at IS NOT NULL
        )
    ),
    ADD CONSTRAINT activity_name_not_blank CHECK (name = '' OR name ~ '[^[:space:]]'),
    ADD CONSTRAINT activity_schedule_valid CHECK (
        (scheduled_start_at IS NULL OR (time_zone IS NOT NULL AND isfinite(scheduled_start_at)))
        AND (scheduled_end_at IS NULL OR (
            scheduled_start_at IS NOT NULL
            AND isfinite(scheduled_end_at)
            AND scheduled_end_at >= scheduled_start_at
        ))
    );

CREATE INDEX activities_public ON activities.activities (scheduled_start_at, id)
    WHERE status = 'PUBLISHED' AND visibility = 'PUBLIC';

-- Profile photo and banner. Development keeps the bytes here behind authorized routes,
-- like the design objects; object storage replaces the table behind the same keys.
CREATE TABLE activities.media (
    organizer_id UUID NOT NULL,
    activity_id UUID NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('profile', 'banner')),
    media_type TEXT NOT NULL CHECK (media_type IN ('image/png', 'image/jpeg', 'image/webp')),
    bytes BYTEA NOT NULL CHECK (octet_length(bytes) BETWEEN 1 AND 2097152),
    sha256 BYTEA NOT NULL,
    updated_by TEXT NOT NULL CHECK (btrim(updated_by) <> ''),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (activity_id, kind),
    CHECK (sha256 = sha256(bytes)),
    FOREIGN KEY (organizer_id, activity_id)
        REFERENCES activities.activities (organizer_id, id) ON DELETE CASCADE
);

-- Ticket types prepared on the draft. Ticketing (F05) takes over sales and stock;
-- until then a type is on sale while the clock is inside its window.
CREATE TABLE ticketing.ticket_types (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL,
    activity_id UUID NOT NULL,
    position SMALLINT NOT NULL CHECK (position BETWEEN 1 AND 20),
    name TEXT NOT NULL CHECK (name ~ '[^[:space:]]' AND char_length(name) <= 80),
    price_idr BIGINT NOT NULL CHECK (price_idr BETWEEN 0 AND 100000000),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    sale_start_at TIMESTAMPTZ NOT NULL CHECK (isfinite(sale_start_at)),
    sale_end_at TIMESTAMPTZ NOT NULL CHECK (isfinite(sale_end_at)),
    CHECK (sale_end_at > sale_start_at),
    UNIQUE (activity_id, position),
    FOREIGN KEY (organizer_id, activity_id)
        REFERENCES activities.activities (organizer_id, id) ON DELETE CASCADE
);

-- One draft per operation key, so a retried create returns the same Activity.
CREATE TABLE activities.create_operations (
    organizer_id UUID NOT NULL REFERENCES organizers.organizers (id),
    idempotency_key TEXT NOT NULL CHECK (
        idempotency_key = btrim(idempotency_key) AND char_length(idempotency_key) BETWEEN 1 AND 100
    ),
    activity_id UUID NOT NULL,
    created_by TEXT NOT NULL CHECK (btrim(created_by) <> ''),
    PRIMARY KEY (organizer_id, idempotency_key),
    FOREIGN KEY (organizer_id, activity_id)
        REFERENCES activities.activities (organizer_id, id) ON DELETE CASCADE
);

-- `activities.activities` already has its row audit from the Hub projections.
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON activities.media
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('activity_id', 'kind');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON ticketing.ticket_types
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON activities.create_operations
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('organizer_id', 'idempotency_key');

-- Permissions. The creating owner prepares drafts from the start. Publishing is a grant
-- that exists only while the organizer's application is approved: it is added when the
-- decision lands and removed when the status leaves `approved` (which also unlists its Activities), and publication also
-- re-reads the status in its own transaction. Nothing here comes from a legacy role.
CREATE FUNCTION activities.owner_draft_permissions() RETURNS text[]
LANGUAGE sql IMMUTABLE SET search_path = pg_catalog AS $$
    SELECT ARRAY['activities.read', 'activities.create', 'activities.edit', 'wristbands.orders.create']
$$;

CREATE FUNCTION activities.sync_publish_grant() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    IF NEW.status = 'approved' THEN
        INSERT INTO organizers.membership_permissions (membership_id, permission)
        SELECT m.id, 'activities.publish'
        FROM organizers.memberships m
        WHERE m.organizer_id = NEW.organizer_id AND m.role = 'owner' AND m.revoked_at IS NULL
        ON CONFLICT DO NOTHING;
    ELSIF TG_OP = 'UPDATE' AND OLD.status = 'approved' THEN
        DELETE FROM organizers.membership_permissions p
        USING organizers.memberships m
        WHERE p.membership_id = m.id AND m.organizer_id = NEW.organizer_id
          AND p.permission = 'activities.publish';
        -- A listing is withdrawn with the approval. Approving again does not put it
        -- back on sale; the organizer lists it again on purpose.
        UPDATE activities.activities
        SET visibility = 'PRIVATE', revision = revision + 1
        WHERE organizer_id = NEW.organizer_id AND status = 'PUBLISHED' AND visibility = 'PUBLIC';
    END IF;
    RETURN NULL;
END;
$$;

CREATE TRIGGER publish_grant_follows_approval
    AFTER INSERT OR UPDATE OF status ON organizers.applications
    FOR EACH ROW EXECUTE FUNCTION activities.sync_publish_grant();

-- Owners that exist already: drafts for every owner with an application, and
-- publication for owners of an approved application.
INSERT INTO organizers.membership_permissions (membership_id, permission)
SELECT m.id, p
FROM organizers.memberships m
JOIN organizers.applications a ON a.organizer_id = m.organizer_id
CROSS JOIN unnest(activities.owner_draft_permissions()) AS p
WHERE m.role = 'owner' AND m.revoked_at IS NULL
ON CONFLICT DO NOTHING;

INSERT INTO organizers.membership_permissions (membership_id, permission)
SELECT m.id, 'activities.publish'
FROM organizers.memberships m
JOIN organizers.applications a ON a.organizer_id = m.organizer_id AND a.status = 'approved'
WHERE m.role = 'owner' AND m.revoked_at IS NULL
ON CONFLICT DO NOTHING;
