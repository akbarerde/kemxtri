-- Runs once on an empty volume. Zitadel connects as this unprivileged owner.
\getenv password ZITADEL_DB_PASSWORD
CREATE ROLE zitadel LOGIN PASSWORD :'password';
CREATE DATABASE zitadel OWNER zitadel;
