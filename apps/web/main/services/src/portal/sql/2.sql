CREATE TABLE devices (
      id TEXT PRIMARY KEY,
      token_hash TEXT NOT NULL UNIQUE,
      label TEXT NOT NULL,
      created_at_ms INTEGER NOT NULL,
      last_seen_ms INTEGER
    ) STRICT;
    CREATE TABLE price_tables (
      version INTEGER PRIMARY KEY,
      json TEXT NOT NULL,
      published_at_ms INTEGER NOT NULL
    ) STRICT;