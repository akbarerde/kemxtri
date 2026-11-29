import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { env } from "../env.ts"

let database: DatabaseSync | undefined

export function db(): DatabaseSync {
  if (database) return database

  const dir = env().PORTAL_DATA_DIR
  mkdirSync(dir, { recursive: true })
  const connection = new DatabaseSync(join(dir, "portal.db"))
  try {
    connection.exec(
      "PRAGMA busy_timeout=5000; PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON"
    )
    database = connection
    return database
  } catch (error) {
    connection.close()
    throw error
  }
}
