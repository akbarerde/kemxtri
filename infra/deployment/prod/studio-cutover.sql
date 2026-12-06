-- Return only a commitment to the database and Studio transaction state.
SELECT
    (SELECT system_identifier FROM pg_control_system()),
    current_database(),
    (SELECT count(*) FROM audit.audit_logs WHERE target_type LIKE 'studio.%'),
    md5(coalesce(string_agg(
        md5(jsonb_build_array(user_id, key, command, status, body, created_at_ms)::text),
        '' ORDER BY user_id COLLATE "C", key COLLATE "C"
    ), ''))
FROM system.idempotency
WHERE left(key, 3) = 'ob-'
   OR command IN ('studio_project_facts', 'studio_wristband_facts', 'studio_delete_facts',
                  'codes_retire', 'production_event', 'production_return');
