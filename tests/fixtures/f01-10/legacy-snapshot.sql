-- Run before and after Core migration. The snapshot contains only fixture references and values.
SELECT jsonb_build_object(
    'accounts', (
        SELECT jsonb_agg(jsonb_build_object(
            'id', id, 'kind', kind, 'role', role, 'verified', verified, 'disabled', disabled,
            'has_password', password IS NOT NULL, 'has_google_subject', google_subject IS NOT NULL
        ) ORDER BY id)
        FROM accounts.users
        WHERE id IN ('10100000-0000-4000-8000-000000000001', '10100000-0000-4000-8000-000000000002',
                     '10100000-0000-4000-8000-000000000003')
    ),
    'item', (
        SELECT to_jsonb(i) FROM inventory.items i WHERE id = '10100000-0000-4000-8000-000000000004'
    ),
    'movements', (
        SELECT jsonb_agg(to_jsonb(m) ORDER BY id) FROM inventory.stock_movements m
        WHERE item_id = '10100000-0000-4000-8000-000000000004' AND reference = 'F01-STOCK'
    ),
    'project', (
        SELECT to_jsonb(p) FROM studio.projects p WHERE id = '10100000-0000-4000-8000-000000000010'
    ),
    'wristband', (
        SELECT to_jsonb(w) FROM studio.wristbands w WHERE id = '10100000-0000-4000-8000-000000000011'
    ),
    'bundle', (
        SELECT to_jsonb(b) FROM studio.bundles b
        WHERE project_id = '10100000-0000-4000-8000-000000000010' AND version = 1
    )
);
