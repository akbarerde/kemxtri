import { db } from "./index"

export const migrations: ReadonlyArray<readonly [number, string]> = []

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
