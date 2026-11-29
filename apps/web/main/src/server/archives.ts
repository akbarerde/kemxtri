import "@tanstack/react-start/server-only"
import { constants, readdirSync, statSync } from "node:fs"
import { open } from "node:fs/promises"
import { basename, join } from "node:path"
import { Readable } from "node:stream"
import { env } from "./env"
import type { BackupInfo, FileInfo } from "./protocol.gen"

export const KEEP_BACKUPS = 14

export function isBackupName(name: string) {
  return name.length === 20 && /^portal-\d{4}-\d{2}-\d{2}\.db$/.test(name)
}

export function isSha256(value: string) {
  return value.length === 64 && /^[0-9a-f]+$/.test(value)
}

export function backupDirectory() {
  return join(env().PORTAL_DATA_DIR, "backups")
}

function fileDirectory() {
  return join(env().PORTAL_DATA_DIR, "files")
}

function missing(error: unknown) {
  return (
    error instanceof Error &&
    "code" in error &&
    (error.code === "ENOENT" ||
      error.code === "ENOTDIR" ||
      error.code === "ELOOP")
  )
}

function names(directory: string) {
  try {
    return readdirSync(directory, { withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) => entry.name)
  } catch (error) {
    if (missing(error)) return []
    throw error
  }
}

export function backupNames() {
  return names(backupDirectory()).filter(isBackupName).sort().reverse()
}

export function listBackups(): Array<BackupInfo> {
  const directory = backupDirectory()
  return backupNames().flatMap((name) => {
    const info = statSync(join(directory, name), { throwIfNoEntry: false })
    return info?.isFile()
      ? [{ name, size: info.size, created_at_ms: info.mtimeMs }]
      : []
  })
}

function fileNames() {
  const files = new Map<string, string>()
  for (const name of names(fileDirectory()).sort()) {
    const match = /^([0-9a-f]{64})\.([a-z0-9]{1,12})$/.exec(name)
    if (!match || match[0] !== name) continue
    const [, sha, ext] = match
    if (!files.has(sha)) {
      files.set(sha, ext)
    }
  }
  return files
}

export function listFiles(after: string): Array<FileInfo> {
  const directory = fileDirectory()
  const result: Array<FileInfo> = []
  for (const [sha256, ext] of fileNames()) {
    if (sha256 <= after) continue
    const info = statSync(join(directory, `${sha256}.${ext}`), {
      throwIfNoEntry: false,
    })
    if (info?.isFile()) result.push({ sha256, ext, size: info.size })
    if (result.length === 500) break
  }
  return result
}

export function backupResponse(name: string) {
  return isBackupName(name)
    ? streamArchive(join(backupDirectory(), name))
    : new Response(null, { status: 404 })
}

export function fileResponse(sha: string) {
  const ext = isSha256(sha) ? fileNames().get(sha) : undefined
  return ext
    ? streamArchive(join(fileDirectory(), `${sha}.${ext}`))
    : new Response(null, { status: 404 })
}

async function streamArchive(path: string) {
  try {
    const file = await open(path, constants.O_RDONLY | constants.O_NOFOLLOW)
    try {
      const info = await file.stat()
      if (!info.isFile()) {
        await file.close()
        return new Response(null, { status: 404 })
      }
      const stream = Readable.toWeb(
        file.createReadStream()
      ) as ReadableStream<Uint8Array>
      return new Response(stream, {
        headers: {
          "Content-Type": "application/octet-stream",
          "Content-Length": String(info.size),
          "Content-Disposition": `attachment; filename="${basename(path)}"`,
          "Cache-Control": "no-store",
        },
      })
    } catch (error) {
      await file.close()
      throw error
    }
  } catch (error) {
    if (missing(error)) return new Response(null, { status: 404 })
    throw error
  }
}
