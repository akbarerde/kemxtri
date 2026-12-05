CREATE SCHEMA identity;
CREATE SCHEMA organizers;
CREATE SCHEMA activities;
CREATE SCHEMA catalog;
CREATE SCHEMA commerce;
CREATE SCHEMA wristbands;
CREATE SCHEMA ticketing;
CREATE SCHEMA pos;
CREATE SCHEMA redemption;
CREATE SCHEMA access;
CREATE SCHEMA payments;
CREATE SCHEMA fulfillment;
CREATE SCHEMA notifications;
CREATE SCHEMA reporting;
CREATE SCHEMA audit;
-- system is already owned by the Hub system module.

CREATE TABLE identity.user_refs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    legacy_user_id TEXT NOT NULL UNIQUE REFERENCES accounts.users(id) ON DELETE CASCADE
);

LOCK TABLE accounts.users IN SHARE ROW EXCLUSIVE MODE;

INSERT INTO identity.user_refs (id, legacy_user_id)
SELECT CASE WHEN id ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
            THEN id::uuid ELSE gen_random_uuid() END,
       id
FROM accounts.users;

CREATE FUNCTION identity.link_legacy_user() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    INSERT INTO identity.user_refs (id, legacy_user_id)
    VALUES (CASE WHEN NEW.id ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
                 THEN NEW.id::uuid ELSE gen_random_uuid() END,
            NEW.id);
    RETURN NEW;
END;
$$;

CREATE TRIGGER link_core_identity
    AFTER INSERT ON accounts.users
    FOR EACH ROW EXECUTE FUNCTION identity.link_legacy_user();

CREATE TABLE organizers.organizers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid()
);

CREATE TABLE organizers.memberships (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL REFERENCES organizers.organizers(id),
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    revoked_at TIMESTAMPTZ,
    UNIQUE (organizer_id, id),
    UNIQUE (organizer_id, user_id)
);

CREATE TABLE activities.activities (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL REFERENCES organizers.organizers(id),
    UNIQUE (organizer_id, id)
);

CREATE TABLE organizers.assignments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL,
    activity_id UUID NOT NULL,
    membership_id UUID NOT NULL,
    scope TEXT NOT NULL CHECK (btrim(scope) <> ''),
    point_ref TEXT NOT NULL CHECK (btrim(point_ref) <> ''),
    revoked_at TIMESTAMPTZ,
    FOREIGN KEY (organizer_id, activity_id)
        REFERENCES activities.activities(organizer_id, id),
    FOREIGN KEY (organizer_id, membership_id)
        REFERENCES organizers.memberships(organizer_id, id) ON DELETE CASCADE,
    UNIQUE (organizer_id, activity_id, membership_id, scope, point_ref)
);

CREATE TABLE organizers.membership_permissions (
    membership_id UUID NOT NULL REFERENCES organizers.memberships(id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (btrim(permission) <> ''),
    PRIMARY KEY (membership_id, permission)
);

CREATE TABLE organizers.assignment_permissions (
    assignment_id UUID NOT NULL REFERENCES organizers.assignments(id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (btrim(permission) <> ''),
    PRIMARY KEY (assignment_id, permission)
);

CREATE TABLE audit.audit_logs (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id TEXT NOT NULL CHECK (btrim(actor_id) <> ''),
    action TEXT NOT NULL CHECK (btrim(action) <> ''),
    target_type TEXT NOT NULL CHECK (btrim(target_type) <> ''),
    target_ref JSONB NOT NULL CHECK (jsonb_typeof(target_ref) = 'object'),
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    reason TEXT NOT NULL CHECK (btrim(reason) <> ''),
    outcome TEXT NOT NULL CHECK (outcome IN ('succeeded', 'denied'))
);

CREATE TABLE audit.target_generations (
    target_type TEXT PRIMARY KEY,
    generation BIGINT NOT NULL CHECK (generation > 0)
);

CREATE FUNCTION audit.record_row_change() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
DECLARE
    row_data jsonb := CASE WHEN TG_OP = 'DELETE' THEN to_jsonb(OLD) ELSE to_jsonb(NEW) END;
    relation_name text := format('%I.%I', TG_TABLE_SCHEMA, TG_TABLE_NAME);
    target jsonb := jsonb_build_object('audit_generation', coalesce((
        SELECT generation FROM audit.target_generations WHERE target_type = relation_name
    ), 0));
    key_name text;
    actor text := nullif(current_setting('kemxtri.audit_actor', true), '');
BEGIN
    FOREACH key_name IN ARRAY TG_ARGV LOOP
        target := target || jsonb_build_object(key_name, row_data -> key_name);
    END LOOP;
    INSERT INTO audit.audit_logs (actor_id, action, target_type, target_ref, reason, outcome)
    VALUES (coalesce(actor, 'db:' || session_user), lower(TG_OP),
            relation_name, target,
            coalesce(nullif(current_setting('kemxtri.audit_reason', true), ''), 'database_write'),
            'succeeded');
    RETURN NULL;
END;
$$;
