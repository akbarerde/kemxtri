import "@tanstack/react-start/server-only"
import { timingSafeEqual } from "node:crypto"
import { db } from "../db"
import { hashToken } from "./token"

interface Device {
  id: string
  label: string
}

function unauthorized(): never {
  throw Response.json(
    { error: "device" },
    {
      status: 401,
      headers: { "Cache-Control": "no-store", "WWW-Authenticate": "Bearer" },
    }
  )
}

export function requireDevice(request: Request): Device {
  const token = /^Bearer ([A-Za-z0-9_-]{43})$/i.exec(
    request.headers.get("Authorization") ?? ""
  )?.[1]
  if (!token) unauthorized()

  const hash = hashToken(token)
  const connection = db()
  const rows = connection
    .prepare("SELECT id, label, token_hash FROM devices")
    .all() as unknown as Array<Device & { token_hash: string }>
  let device: Device | undefined
  for (const { id, label, token_hash } of rows) {
    if (timingSafeEqual(hash, Buffer.from(token_hash, "hex")))
      device = { id, label }
  }
  if (!device) unauthorized()
  connection
    .prepare("UPDATE devices SET last_seen_ms = ? WHERE id = ?")
    .run(Date.now(), device.id)
  return device
}
