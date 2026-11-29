import { randomBytes, randomUUID } from "node:crypto"
import { db } from "../src/server/db/index.ts"
import { hashToken } from "../src/server/console/token.ts"

const label = process.argv[2]?.trim()
if (!label || process.argv.length !== 3) {
  console.error("Usage: node scripts/device-token.ts <label>")
  process.exit(1)
}

const token = randomBytes(32).toString("base64url")
const connection = db()
connection.exec("BEGIN IMMEDIATE")
try {
  connection.prepare("DELETE FROM devices WHERE label = ?").run(label)
  connection
    .prepare(
      "INSERT INTO devices (id, token_hash, label, created_at_ms) VALUES (?, ?, ?, ?)"
    )
    .run(randomUUID(), hashToken(token).toString("hex"), label, Date.now())
  connection.exec("COMMIT")
} catch (error) {
  connection.exec("ROLLBACK")
  throw error
}
console.log(token)
