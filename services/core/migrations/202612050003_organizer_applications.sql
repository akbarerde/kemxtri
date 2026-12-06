-- F02-01: tenants, owner membership and organizer applications.
--
-- An account stays the buyer identity (accounts.users, identity.user_refs). An
-- organizer is a separate tenant that accounts join through a membership. Nothing
-- here is derived from organizer.profiles.user_id: a Hub profile proves only who
-- the profile belongs to. Owner membership and the grants below are written when
-- an account starts a draft (organizers.applications), never by this migration.

ALTER TABLE organizers.organizers
    ADD COLUMN kind TEXT CHECK (kind IN ('personal', 'organization')),
    ADD COLUMN created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    ADD CONSTRAINT organizers_id_kind UNIQUE (id, kind);

-- Existing rows stay 'staff': ownership is proven only by creating the organizer.
ALTER TABLE organizers.memberships
    ADD COLUMN role TEXT NOT NULL DEFAULT 'staff' CHECK (role IN ('owner', 'staff'));

CREATE TABLE organizers.applications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('personal', 'organization')),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN (
        'draft', 'submitted', 'under_review', 'revision_required',
        'approved', 'rejected', 'appeal_under_review'
    )),
    created_by TEXT NOT NULL CHECK (btrim(created_by) <> ''),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    -- The owner's Hub profile, for contact prefill only. It never carries a decision.
    legacy_user_id TEXT REFERENCES organizers.legacy_profiles(legacy_user_id) ON DELETE SET NULL,
    -- The application and its organizer always agree on the kind.
    FOREIGN KEY (organizer_id, kind) REFERENCES organizers.organizers(id, kind),
    UNIQUE (organizer_id, id)
);

-- Decisions already made by a reviewer. A status other than the draft path needs a
-- decision here, so a migrated profile cannot become approved without evidence.
CREATE TABLE organizers.application_decisions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL,
    application_id UUID NOT NULL,
    round INTEGER NOT NULL CHECK (round >= 1),
    outcome TEXT NOT NULL CHECK (outcome IN ('approved', 'rejected', 'revision_required')),
    decided_by TEXT NOT NULL CHECK (btrim(decided_by) <> ''),
    decided_at TIMESTAMPTZ NOT NULL,
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    -- Where the decision was recorded, so an import can be traced and replayed.
    source_ref TEXT NOT NULL CHECK (btrim(source_ref) <> ''),
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id),
    UNIQUE (application_id, round, source_ref)
);

-- Two different outcomes in one round are a conflict that blocks approval.
CREATE VIEW organizers.decision_conflicts AS
SELECT application_id, round, count(DISTINCT outcome) AS outcomes
FROM organizers.application_decisions
GROUP BY application_id, round
HAVING count(DISTINCT outcome) > 1;

CREATE FUNCTION organizers.decision_evidence(application UUID, wanted TEXT) RETURNS boolean
LANGUAGE sql STABLE SET search_path = pg_catalog AS $$
    SELECT EXISTS (
        SELECT 1 FROM organizers.application_decisions d
        WHERE d.application_id = application AND d.outcome = wanted
          AND d.round = (SELECT max(round) FROM organizers.application_decisions
                         WHERE application_id = application)
          AND NOT EXISTS (
              SELECT 1 FROM organizers.application_decisions c
              WHERE c.application_id = d.application_id AND c.round = d.round
                AND c.outcome <> d.outcome)
    )
$$;

CREATE FUNCTION organizers.require_decision_evidence() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    IF NEW.status IN ('approved', 'rejected', 'revision_required')
       AND (TG_OP = 'INSERT' OR NEW.status IS DISTINCT FROM OLD.status)
       AND NOT organizers.decision_evidence(NEW.id, NEW.status) THEN
        RAISE EXCEPTION 'application status % needs a matching decision', NEW.status
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER require_decision_evidence
    BEFORE INSERT OR UPDATE OF status ON organizers.applications
    FOR EACH ROW EXECUTE FUNCTION organizers.require_decision_evidence();

CREATE FUNCTION organizers.keep_decision_history() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'application decisions are append-only'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE TRIGGER keep_decision_history
    BEFORE UPDATE OR DELETE ON organizers.application_decisions
    FOR EACH ROW EXECUTE FUNCTION organizers.keep_decision_history();

-- One row per account operation, so a retry with the same key returns the same
-- organizer and draft instead of creating another.
CREATE TABLE organizers.draft_operations (
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    idempotency_key TEXT NOT NULL CHECK (
        idempotency_key = btrim(idempotency_key) AND char_length(idempotency_key) BETWEEN 1 AND 100
    ),
    kind TEXT NOT NULL CHECK (kind IN ('personal', 'organization')),
    organizer_id UUID NOT NULL REFERENCES organizers.organizers(id),
    application_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (user_id, idempotency_key),
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id)
);

CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.applications
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.application_decisions
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.draft_operations
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('user_id', 'idempotency_key');
