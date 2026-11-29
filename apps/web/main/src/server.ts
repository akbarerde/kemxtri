import {
  createStartHandler,
  defaultStreamHandler,
  createServerEntry,
} from "@tanstack/react-start/server"
import { getMigrations } from "better-auth/db/migration"
import { createAuth } from "./server/auth"
import { migrate, migrations } from "./server/db/migrations"

const handle = createStartHandler(defaultStreamHandler)
let ready: Promise<void> | undefined

async function initialize() {
  migrate(migrations)
  const { runMigrations } = await getMigrations(createAuth().options)
  await runMigrations()
}

export default createServerEntry({
  async fetch(request) {
    await (ready ??= initialize())
    return handle(request)
  },
})
