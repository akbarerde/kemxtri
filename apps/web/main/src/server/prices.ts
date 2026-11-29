import "@tanstack/react-start/server-only"
import { db } from "./db"
import type { PriceTable } from "./protocol.gen"

export function latestPriceTable(): PriceTable | null {
  const row = db()
    .prepare("SELECT json FROM price_tables ORDER BY version DESC LIMIT 1")
    .get()
  return typeof row?.json === "string"
    ? (JSON.parse(row.json) as PriceTable)
    : null
}

export function latestPriceVersion(): number | null {
  const version = db()
    .prepare("SELECT MAX(version) AS version FROM price_tables")
    .get()?.version
  return typeof version === "number" ? version : null
}

export function publishPrices(table: PriceTable) {
  const connection = db()
  connection.exec("BEGIN IMMEDIATE")
  try {
    const current = latestPriceVersion() ?? 0
    if (table.version > current) {
      connection
        .prepare(
          "INSERT INTO price_tables (version, json, published_at_ms) VALUES (?, ?, ?)"
        )
        .run(table.version, JSON.stringify(table), Date.now())
      connection
        .prepare("DELETE FROM price_tables WHERE version < ?")
        .run(table.version)
    }
    connection.exec("COMMIT")
  } catch (error) {
    connection.exec("ROLLBACK")
    throw error
  }
}
