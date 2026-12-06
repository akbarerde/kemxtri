-- F02-02: what an applicant fills in, the private proofs, and each submitted round.
--
-- All three tables belong to one organizer application (F02-01). Core resolves the
-- application and the organizer from storage and checks the caller's membership
-- and grant in the same transaction before it reads or writes any of them.

-- The applicant's answers. A draft may be incomplete, so every value defaults to
-- empty. Full tax and account numbers live only here; summaries show a masked tail.
CREATE TABLE organizers.application_forms (
    application_id UUID PRIMARY KEY,
    organizer_id UUID NOT NULL,
    version BIGINT NOT NULL DEFAULT 1 CHECK (version >= 1),
    name TEXT NOT NULL DEFAULT '' CHECK (char_length(name) <= 80),
    email TEXT NOT NULL DEFAULT '' CHECK (char_length(email) <= 254),
    address TEXT NOT NULL DEFAULT '' CHECK (char_length(address) <= 240),
    city TEXT NOT NULL DEFAULT '' CHECK (char_length(city) <= 60),
    postal_code TEXT NOT NULL DEFAULT '' CHECK (postal_code ~ '^([0-9]{5})?$'),
    contact_phone TEXT NOT NULL DEFAULT '' CHECK (char_length(contact_phone) <= 30),
    company_phone TEXT NOT NULL DEFAULT '' CHECK (char_length(company_phone) <= 30),
    nib TEXT NOT NULL DEFAULT '' CHECK (char_length(nib) <= 30),
    responsible_name TEXT NOT NULL DEFAULT '' CHECK (char_length(responsible_name) <= 60),
    identity_type TEXT NOT NULL DEFAULT '' CHECK (char_length(identity_type) <= 40),
    identity_number TEXT NOT NULL DEFAULT '' CHECK (char_length(identity_number) <= 40),
    tax_id TEXT NOT NULL DEFAULT '' CHECK (char_length(tax_id) <= 30),
    bank_name TEXT NOT NULL DEFAULT '' CHECK (char_length(bank_name) <= 80),
    account_number TEXT NOT NULL DEFAULT '' CHECK (char_length(account_number) <= 40),
    -- The version of the Hub profile the contact fields were prefilled from.
    profile_version BIGINT CHECK (profile_version IS NULL OR profile_version >= 0),
    -- When the applicant agreed to the stated purpose and data access.
    access_granted_at TIMESTAMPTZ,
    updated_by TEXT NOT NULL CHECK (btrim(updated_by) <> ''),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id) ON DELETE CASCADE
);

-- Proofs are private rows, never served by a public route. A replaced proof that an
-- earlier round used is kept as superseded so that round can still be compared.
CREATE TABLE organizers.application_documents (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    organizer_id UUID NOT NULL,
    application_id UUID NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('identity', 'bank', 'tax', 'nib')),
    media_type TEXT NOT NULL CHECK (media_type IN ('application/pdf', 'image/jpeg', 'image/png')),
    size_bytes INTEGER NOT NULL CHECK (size_bytes > 0),
    sha256 BYTEA NOT NULL CHECK (octet_length(sha256) = 32),
    content BYTEA NOT NULL CHECK (octet_length(content) = size_bytes),
    uploaded_by TEXT NOT NULL CHECK (btrim(uploaded_by) <> ''),
    uploaded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    superseded_at TIMESTAMPTZ,
    -- The first round that was submitted with this proof. A replaced proof that no
    -- round used is deleted; one a round used stays so that round can be compared.
    submitted_round INTEGER CHECK (submitted_round IS NULL OR submitted_round >= 1),
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX application_documents_current
    ON organizers.application_documents (application_id, kind) WHERE superseded_at IS NULL;

-- One row per complete submission. A correction starts the next round. The row
-- never changes, so the deadline an applicant was shown stays the deadline.
CREATE TABLE organizers.application_rounds (
    application_id UUID NOT NULL,
    organizer_id UUID NOT NULL,
    round INTEGER NOT NULL CHECK (round >= 1),
    submitted_at TIMESTAMPTZ NOT NULL,
    review_due_at TIMESTAMPTZ NOT NULL,
    masked_tax_id TEXT NOT NULL CHECK (masked_tax_id ~ '^[*]{4}[0-9]{0,4}$'),
    masked_account_number TEXT NOT NULL CHECK (masked_account_number ~ '^[*]{4}[0-9]{0,4}$'),
    submitted_by TEXT NOT NULL CHECK (btrim(submitted_by) <> ''),
    PRIMARY KEY (application_id, round),
    CHECK (review_due_at > submitted_at),
    FOREIGN KEY (organizer_id, application_id)
        REFERENCES organizers.applications(organizer_id, id) ON DELETE CASCADE
);

CREATE FUNCTION organizers.keep_round_receipt() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    RAISE EXCEPTION 'a submitted round does not change'
        USING ERRCODE = 'check_violation';
END;
$$;

CREATE TRIGGER keep_round_receipt
    BEFORE UPDATE ON organizers.application_rounds
    FOR EACH ROW EXECUTE FUNCTION organizers.keep_round_receipt();

-- The audit trail records keys and the action, never answers or file bytes.
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.application_forms
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('application_id');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.application_documents
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id', 'application_id', 'kind');
CREATE TRIGGER core_row_audit
    AFTER INSERT OR UPDATE OR DELETE ON organizers.application_rounds
    FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('application_id', 'round');
