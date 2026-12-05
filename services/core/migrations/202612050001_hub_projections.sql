-- Each projection keeps the original ID and uses the legacy module as its only writer.
CREATE OR REPLACE VIEW identity.users WITH (security_invoker = true) AS
SELECT r.id, u.id AS legacy_user_id, u.kind, u.verified, u.disabled
FROM accounts.users u JOIN identity.user_refs r ON r.legacy_user_id = u.id;

CREATE OR REPLACE VIEW organizers.legacy_profile_refs WITH (security_invoker = true) AS
SELECT p.user_id AS legacy_user_id, r.id AS user_id, p.version,
       'epoch'::timestamptz + (p.updated_at_ms / 1000) * interval '1 second'
           + (p.updated_at_ms % 1000) * interval '1 millisecond' AS updated_at
FROM organizer.profiles p JOIN identity.user_refs r ON r.legacy_user_id = p.user_id;

CREATE OR REPLACE VIEW catalog.legacy_price_tables WITH (security_invoker = true) AS
SELECT version, json, saved_at_ms, revision
FROM organizer.price_tables WHERE state = 'published' OFFSET 0;

CREATE OR REPLACE VIEW commerce.legacy_erp_orders WITH (security_invoker = true) AS
SELECT * FROM sales.orders OFFSET 0;

CREATE OR REPLACE VIEW wristbands.legacy_studio_projects WITH (security_invoker = true) AS
SELECT * FROM studio.projects OFFSET 0;

CREATE OR REPLACE VIEW wristbands.legacy_studio_wristbands WITH (security_invoker = true) AS
SELECT * FROM studio.wristbands OFFSET 0;

CREATE OR REPLACE VIEW wristbands.legacy_issued_codes WITH (security_invoker = true) AS
SELECT * FROM studio.issued_codes OFFSET 0;

CREATE OR REPLACE VIEW payments.legacy_ledger_lines WITH (security_invoker = true) AS
SELECT * FROM finance.entry_lines OFFSET 0;

CREATE OR REPLACE VIEW payments.legacy_erp_sales_payments WITH (security_invoker = true) AS
SELECT * FROM sales.payments OFFSET 0;

CREATE OR REPLACE VIEW payments.legacy_erp_purchasing_payments WITH (security_invoker = true) AS
SELECT * FROM purchasing.payments OFFSET 0;

CREATE OR REPLACE VIEW fulfillment.legacy_erp_deliveries WITH (security_invoker = true) AS
SELECT * FROM sales.deliveries OFFSET 0;

CREATE OR REPLACE VIEW system.legacy_tenant_reviews WITH (security_invoker = true) AS
SELECT 'organizer.profiles'::text AS source, p.user_id AS legacy_id,
       'account_profile_without_verified_organizer'::text AS reason
FROM organizer.profiles p
UNION ALL
SELECT 'studio.projects', p.id,
       CASE WHEN p.sales_order_id IS NOT NULL AND o.id IS NULL THEN 'missing_sales_order'
            WHEN p.customer_id IS NOT NULL AND c.id IS NULL THEN 'missing_customer'
            ELSE 'no_organizer_or_activity_reference' END
FROM studio.projects p
LEFT JOIN sales.orders o ON o.id = p.sales_order_id
LEFT JOIN partners.partners c ON c.id = p.customer_id
UNION ALL
SELECT 'sales.orders', id, 'erp_order_without_organizer_or_activity_reference'
FROM sales.orders
UNION ALL
SELECT 'studio.issued_codes', c.code,
       CASE WHEN p.id IS NULL THEN 'missing_project'
            WHEN w.id IS NULL THEN 'missing_wristband'
            ELSE 'wristband_belongs_to_different_project' END
FROM studio.issued_codes c
LEFT JOIN studio.projects p ON p.id = c.project_id
LEFT JOIN studio.wristbands w ON w.id = c.wristband_id
WHERE p.id IS NULL OR w.id IS NULL OR w.project_id <> c.project_id;

-- Rebuild after the existing import reset replaces source tables. Retain the
-- audit table itself and record only identifiers, never entire legacy rows.
DO $$
DECLARE
    source record;
BEGIN
    FOR source IN
        SELECT n.nspname AS schema_name, c.relname AS table_name,
               CASE WHEN n.nspname = 'studio' AND c.relname = 'issued_codes'
                    THEN '''audit_ref'', ''project_id'', ''wristband_id'''
                    ELSE string_agg(quote_literal(a.attname), ', ' ORDER BY k.ordinality) END AS keys
        FROM pg_index i
        JOIN pg_class c ON c.oid = i.indrelid
        JOIN pg_namespace n ON n.oid = c.relnamespace
        CROSS JOIN LATERAL unnest(i.indkey) WITH ORDINALITY AS k(attnum, ordinality)
        JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
        WHERE i.indisprimary AND (
            n.nspname IN ('organizer', 'studio', 'partners', 'inventory', 'sales',
                          'purchasing', 'finance', 'organizers', 'activities')
            OR (n.nspname = 'accounts' AND c.relname = 'users')
        )
        AND NOT EXISTS (
            SELECT FROM pg_trigger t WHERE t.tgrelid = c.oid AND t.tgname = 'core_row_audit'
        )
        GROUP BY n.nspname, c.relname
    LOOP
        EXECUTE format(
            'CREATE OR REPLACE TRIGGER core_row_audit AFTER INSERT OR UPDATE OR DELETE ON %I.%I
             FOR EACH ROW EXECUTE FUNCTION audit.record_row_change(%s)',
            source.schema_name, source.table_name, source.keys
        );
    END LOOP;
END;
$$;
