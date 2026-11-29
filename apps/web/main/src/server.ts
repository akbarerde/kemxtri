import {
  createStartHandler,
  defaultStreamHandler,
  createServerEntry,
} from "@tanstack/react-start/server"
import { getMigrations } from "better-auth/db/migration"
import { auth } from "./server/auth"
import { migrate, migrations } from "./server/db/migrations"
import { startJobs } from "./server/jobs"

const handle = createStartHandler(defaultStreamHandler)
let ready: Promise<void> | undefined

async function initialize() {
  migrate(migrations)
  const { runMigrations } = await getMigrations(auth().options)
  await runMigrations()
  startJobs()
}

if (process.env.NODE_ENV === "production") {
  ready = initialize()
  await ready
}

export default createServerEntry({
  async fetch(request) {
    // A failed start in development is retried on the next request.
    await (ready ??= initialize().catch((error: unknown) => {
      ready = undefined
      throw error
    }))
    return handle(request)
  },
})
