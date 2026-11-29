import { db } from "./index"

export const migrations: ReadonlyArray<readonly [number, string]> = [
  [
    1,
    `CREATE TABLE profiles (
      user_id TEXT PRIMARY KEY REFERENCES user(id) ON DELETE CASCADE,
      name TEXT NOT NULL,
      contact_person TEXT NOT NULL DEFAULT '',
      phone TEXT NOT NULL,
      address TEXT NOT NULL DEFAULT '',
      city TEXT NOT NULL DEFAULT '',
      postal_code TEXT NOT NULL DEFAULT '',
      tax_id TEXT NOT NULL DEFAULT '',
      language TEXT NOT NULL DEFAULT 'id' CHECK (language IN ('id','en')),
      updated_at_ms INTEGER NOT NULL
    ) STRICT`,
  ],
  [
    2,
    `CREATE TABLE devices (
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
    ) STRICT;`,
  ],
  [
    3,
    `CREATE TABLE profiles_new (
      user_id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      contact_person TEXT NOT NULL DEFAULT '',
      phone TEXT NOT NULL,
      address TEXT NOT NULL DEFAULT '',
      city TEXT NOT NULL DEFAULT '',
      postal_code TEXT NOT NULL DEFAULT '',
      tax_id TEXT NOT NULL DEFAULT '',
      language TEXT NOT NULL DEFAULT 'id' CHECK (language IN ('id','en')),
      updated_at_ms INTEGER NOT NULL
    ) STRICT;
    INSERT INTO profiles_new SELECT * FROM profiles;
    DROP TABLE profiles;
    ALTER TABLE profiles_new RENAME TO profiles;`,
  ],
]

export function migrate(steps: ReadonlyArray<readonly [number, string]>) {
  const connection = db()
  connection.exec(
    "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY) STRICT"
  )
  const applied = connection.prepare(
    "SELECT 1 FROM schema_migrations WHERE version = ?"
  )
  const record = connection.prepare(
    "INSERT INTO schema_migrations (version) VALUES (?)"
  )
  for (const [version, sql] of steps) {
    connection.exec("BEGIN IMMEDIATE")
    try {
      if (!applied.get(version)) {
        connection.exec(sql)
        record.run(version)
      }
      connection.exec("COMMIT")
    } catch (error) {
      connection.exec("ROLLBACK")
      throw error
    }
  }
}
