-- F02-03: reviewer assignment, round alerts and the private-proof read log.
--
-- A round (organizers.application_rounds, F02-02) is what a reviewer works on. One
-- reviewer is assigned per round. Only that reviewer may read the round's proofs and
-- record its decision, which goes to organizers.application_decisions (F02-01) with
-- source_ref 'console'. A round that passes its deadline with no decision gets one
-- alert row. Every proof read is logged without file bytes.

CREATE TABLE organizers.round_assignments (
    application_id UUID NOT NULL,
    organizer_id UUID NOT NULL,
    round INTEGER NOT NULL,
    reviewer TEXT NOT NULL CHECK (btrim(reviewer) <> ''),
    assigned_by TEXT NOT NULL CHECK (btrim(assigned_by) <> ''),
    assigned_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (application_id, round),
    FOREIGN KEY (application_id, round)
        REFERENCES organizers.application_rounds(application_id, round) ON DELETE CASCADE,
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id) ON DELETE CASCADE
);

-- A decided round keeps the reviewer who decided it.
CREATE FUNCTION organizers.keep_assignment_after_decision() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM organizers.application_decisions d
        WHERE d.application_id = OLD.application_id AND d.round = OLD.round
          AND d.source_ref = 'console'
    ) THEN
        RAISE EXCEPTION 'a decided round keeps its reviewer'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER keep_assignment_after_decision
    BEFORE UPDATE ON organizers.round_assignments
    FOR EACH ROW EXECUTE FUNCTION organizers.keep_assignment_after_decision();

-- One alert per round and kind. Raising it again changes nothing.
CREATE TABLE organizers.round_alerts (
    application_id UUID NOT NULL,
    organizer_id UUID NOT NULL,
    round INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('overdue')),
    raised_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (application_id, round, kind),
    FOREIGN KEY (application_id, round)
        REFERENCES organizers.application_rounds(application_id, round) ON DELETE CASCADE
);

-- Who opened which proof and when. Never the bytes.
CREATE TABLE organizers.review_document_reads (
    id BIGSERIAL PRIMARY KEY,
    application_id UUID NOT NULL,
    round INTEGER NOT NULL,
    document_id UUID NOT NULL REFERENCES organizers.application_documents(id) ON DELETE CASCADE,
    read_by TEXT NOT NULL CHECK (btrim(read_by) <> ''),
    read_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (application_id, round)
        REFERENCES organizers.application_rounds(application_id, round) ON DELETE CASCADE
);
CREATE INDEX review_document_reads_application ON organizers.review_document_reads (application_id, round);

CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.round_assignments
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('application_id', 'round');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.round_alerts
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('application_id', 'round', 'kind');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.review_document_reads
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id', 'application_id', 'round');
