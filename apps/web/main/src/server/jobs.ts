import { existsSync, mkdirSync, renameSync, rmSync } from "node:fs"
import { join } from "node:path"
import { backupDirectory, backupNames, KEEP_BACKUPS } from "./archives"
import { db } from "./db"

const jakarta = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Asia/Jakarta",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
})

let started = false

export function startJobs() {
  if (started) return
  started = true
  tick()
  setInterval(tick, 60_000).unref()
}

function tick() {
  try {
    const override =
      process.env.NODE_ENV === "production"
        ? undefined
        : process.env.PORTAL_JOBS_NOW
    const now = override ? new Date(override) : new Date()
    const parts = Object.fromEntries(
      jakarta.formatToParts(now).map(({ type, value }) => [type, value])
    )
    // The first tick from 02:00 on makes the day's snapshot, so a restart
    // around 02:00 does not skip it; the file name keeps it to one per day.
    if (parts.hour < "02") return
    backup(`${parts.year}-${parts.month}-${parts.day}`)
  } catch (error) {
    console.error("Portal nightly backup failed", error)
  }
}

function backup(date: string) {
  const directory = backupDirectory()
  mkdirSync(directory, { recursive: true })
  const target = join(directory, `portal-${date}.db`)
  if (!existsSync(target)) {
    const partial = target + ".part"
    rmSync(partial, { force: true })
    db().prepare("VACUUM INTO ?").run(partial)
    renameSync(partial, target)
  }
  for (const name of backupNames().slice(KEEP_BACKUPS)) {
    rmSync(join(directory, name), { force: true })
  }
}
