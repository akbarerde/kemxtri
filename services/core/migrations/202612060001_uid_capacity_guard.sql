-- A code that a checkout has reserved cannot enter the Studio registry. An insert
-- skips the row, so Studio's register_codes reports it as taken by another
-- wristband and the caller draws a replacement. Changing an existing code to a
-- reserved one raises. Idempotent: the import reset recreates the Studio schema
-- and re-applies this file.
CREATE OR REPLACE FUNCTION wristbands.reject_reserved_uid() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog AS $$
BEGIN
    -- Claims are stored in capitals; codes are compared without regard to case.
    IF EXISTS (
        SELECT FROM wristbands.uid_capacity_claims WHERE code = upper(NEW.code COLLATE "C")
    ) THEN
        IF TG_OP = 'INSERT' THEN
            RETURN NULL;
        END IF;
        RAISE EXCEPTION 'UID code is reserved by a checkout' USING ERRCODE = '23505';
    END IF;
    RETURN NEW;
END;
$$;

CREATE OR REPLACE TRIGGER reject_reserved_uid
    BEFORE INSERT OR UPDATE OF code ON studio.issued_codes
    FOR EACH ROW EXECUTE FUNCTION wristbands.reject_reserved_uid();
