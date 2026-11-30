\getenv server_password POSTGRES_SERVER_PASSWORD

CREATE ROLE kemxtri_server LOGIN PASSWORD :'server_password';

GRANT CREATE ON DATABASE kemxtri TO kemxtri_server;
GRANT CREATE ON SCHEMA public TO kemxtri_server;