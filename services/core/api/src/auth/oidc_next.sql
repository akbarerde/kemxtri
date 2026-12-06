-- Where a web sign-in returns the person. Core stores only a plain path on the
-- same site, checked again before the redirect.
ALTER TABLE accounts.oidc_flows
    ADD COLUMN next_path TEXT CHECK (
        next_path IS NULL OR (
            left(next_path, 1) = '/' AND left(next_path, 2) <> '//'
            AND char_length(next_path) <= 512
            AND position(chr(92) in next_path) = 0
            AND next_path !~ '[[:cntrl:][:space:]]'
        )
    );
