-- Run on the disposable database prepared by the F01-03 prepare_legacy_copy test.
-- Pass bundle_sha and bundle_size from restore.kemxtri via psql -v.
BEGIN;

DELETE FROM studio.bundles
WHERE project_id = 'project-a' AND version = 1 AND sha256 = repeat('a', 64)
    AND size = 100 AND created_by = 'import';

INSERT INTO studio.projects (id, name, updated_at_ms, changed_by, changed_at_ms)
VALUES ('10100000-0000-4000-8000-000000000010', 'F01 Restore Fixture', 0, 'f01-10-fixture', 0);

INSERT INTO studio.wristbands
    (id, project_id, name, quantity, status, updated_at_ms, changed_by, changed_at_ms)
VALUES ('10100000-0000-4000-8000-000000000011', '10100000-0000-4000-8000-000000000010',
    'Admission', 3, 'ready_to_export', 0, 'f01-10-fixture', 0);

INSERT INTO studio.bundles (project_id, version, sha256, size, created_by, created_at_ms)
VALUES ('10100000-0000-4000-8000-000000000010', 1, :'bundle_sha', :'bundle_size'::bigint, 'f01-10-fixture', 0);

COMMIT;
