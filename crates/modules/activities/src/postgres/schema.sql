ALTER TABLE activities.activities
    ADD COLUMN status text NOT NULL DEFAULT 'DRAFT'
        CHECK (status IN ('DRAFT', 'PUBLISHED', 'COMPLETED', 'ARCHIVED', 'CANCELLED')),
    ADD COLUMN visibility text NOT NULL DEFAULT 'PRIVATE'
        CHECK (visibility IN ('PRIVATE', 'PUBLIC')),
    ADD COLUMN name text CHECK (name ~ '[^[:space:]]' AND char_length(name) <= 120),
    ADD COLUMN description text NOT NULL DEFAULT '' CHECK (char_length(description) <= 4000),
    ADD COLUMN location text NOT NULL DEFAULT '' CHECK (char_length(location) <= 240),
    ADD COLUMN venue text NOT NULL DEFAULT '' CHECK (char_length(venue) <= 240),
    ADD COLUMN profile_media_id uuid,
    ADD COLUMN banner_media_id uuid,
    ADD COLUMN scheduled_start_at timestamptz,
    ADD COLUMN scheduled_end_at timestamptz,
    ADD COLUMN time_zone text CHECK (char_length(btrim(time_zone)) BETWEEN 1 AND 128),
    ADD COLUMN revision bigint NOT NULL DEFAULT 1 CHECK (revision > 0),
    ADD CONSTRAINT activity_draft_private CHECK (status <> 'DRAFT' OR visibility = 'PRIVATE'),
    ADD CONSTRAINT activity_metadata_required CHECK (name IS NOT NULL OR status = 'DRAFT'),
    ADD CONSTRAINT activity_schedule_valid CHECK (
        (scheduled_start_at IS NULL OR (time_zone IS NOT NULL AND isfinite(scheduled_start_at)))
        AND (scheduled_end_at IS NULL OR (
            scheduled_start_at IS NOT NULL
            AND isfinite(scheduled_end_at)
            AND scheduled_end_at >= scheduled_start_at
        ))
    );
