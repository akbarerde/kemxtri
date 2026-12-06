-- Hub profile ownership identifies the account. Tenant grants and verification
-- require independent evidence and cannot be derived from this source.
SELECT set_config('kemxtri.audit_actor', 'migration:organizer_onboarding', true);
SELECT set_config('kemxtri.audit_reason', 'legacy_profile_backfill', true);

INSERT INTO organizers.legacy_profiles (
    legacy_user_id, name, contact_person, phone, address, city, postal_code, tax_id,
    language, updated_at_ms, version, changed_by, changed_at_ms
)
SELECT user_id, name, contact_person, phone, address, city, postal_code, tax_id,
       language, updated_at_ms, version, changed_by, changed_at_ms
FROM organizer.profiles
ON CONFLICT (legacy_user_id) DO NOTHING;
