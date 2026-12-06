-- A copy of the Hub account profile for onboarding and reconciliation.
CREATE TABLE organizers.legacy_profiles (
    legacy_user_id TEXT PRIMARY KEY REFERENCES identity.user_refs(legacy_user_id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    contact_person TEXT NOT NULL,
    phone TEXT NOT NULL,
    address TEXT NOT NULL,
    city TEXT NOT NULL,
    postal_code TEXT NOT NULL,
    tax_id TEXT NOT NULL,
    language TEXT NOT NULL CHECK (language IN ('id', 'en')),
    updated_at_ms BIGINT NOT NULL,
    version BIGINT NOT NULL,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);

CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.legacy_profiles
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('legacy_user_id');
