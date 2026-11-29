\getenv server_password POSTGRES_SERVER_PASSWORD
\getenv auth_password POSTGRES_AUTH_PASSWORD

CREATE ROLE kemxtri_server LOGIN PASSWORD :'server_password';
CREATE ROLE kemxtri_auth LOGIN PASSWORD :'auth_password';

GRANT CREATE ON DATABASE kemxtri TO kemxtri_server;
GRANT CREATE ON SCHEMA public TO kemxtri_server;
CREATE SCHEMA auth AUTHORIZATION kemxtri_auth;
