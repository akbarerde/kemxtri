-- F02-03: the first business notification on the F01-09 queue. It carries no challenge:
-- the link opens the applicant's own page, and the mail says only that a result exists.
-- The delivery is identified by the application round, so a repeated decision cannot
-- queue a second mail. `account_id` is the recipient account, checked when the mail is
-- sent so a disabled account no longer receives it.
ALTER TABLE notifications.deliveries DROP CONSTRAINT deliveries_kind_check;
ALTER TABLE notifications.deliveries ADD CONSTRAINT deliveries_kind_check
    CHECK (kind IN ('verification', 'password-reset', 'internal-invitation', 'application-result'));
ALTER TABLE notifications.deliveries ADD COLUMN account_id TEXT
    CHECK (account_id IS NULL OR btrim(account_id) <> '');
