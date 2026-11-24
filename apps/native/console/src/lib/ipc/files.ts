/**
 * File picking, saving and file drops. Like the generated bindings, this is
 * the only place that talks to Tauri for files.
 */
import { getCurrentWebview } from "@tauri-apps/api/webview"
import { open, save } from "@tauri-apps/plugin-dialog"

/** Extensions of the data files Import accepts. */
export const DATA_EXTENSIONS = ["xlsx", "xls", "ods", "csv", "txt"]

const hasExtension = (path: string, extensions: ReadonlyArray<string>) => {
  const lower = path.toLowerCase()
  return extensions.some((extension) => lower.endsWith(`.${extension}`))
}

/** Extensions of the artwork files Import accepts. */
export const ARTWORK_EXTENSIONS = ["pdf", "png", "jpg", "jpeg"]

/** Opens the system file dialog for one artwork; `null` when cancelled. */
export async function pickArtwork(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [
      { name: "Artwork (PDF, PNG, JPG)", extensions: ARTWORK_EXTENSIONS },
    ],
  })
  return typeof path === "string" ? path : null
}

/** Opens the system file dialog for one data file; `null` when cancelled. */
export async function pickDataFile(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "XLSX or CSV", extensions: DATA_EXTENSIONS }],
  })
  return typeof path === "string" ? path : null
}

/** Asks for a folder, starting at `defaultPath`; `null` when cancelled. */
export async function pickFolder(defaultPath?: string): Promise<string | null> {
  const path = await open({ multiple: false, directory: true, defaultPath })
  return typeof path === "string" ? path : null
}

/** Asks where to save a CSV file; `null` when cancelled. */
export async function pickCsvSavePath(
  defaultName: string
): Promise<string | null> {
  return save({
    defaultPath: defaultName,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  })
}

const BACKUP_FILTER = { name: "KEMXTRI backup", extensions: ["zip"] }

/** Asks where to save a backup, starting at `defaultPath`; `null` when cancelled. */
export async function pickBackupSavePath(
  defaultPath: string
): Promise<string | null> {
  return save({ defaultPath, filters: [BACKUP_FILTER] })
}

/** Asks for a backup file, starting in `defaultPath`; `null` when cancelled. */
export async function pickBackupFile(
  defaultPath?: string
): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    defaultPath,
    filters: [BACKUP_FILTER],
  })
  return typeof path === "string" ? path : null
}

const PROJECT_FILTER = { name: "KEMXTRI project", extensions: ["kemxtri"] }

/** Characters Windows forbids in file names. */
const FORBIDDEN = '\\/:*?"<>|'

/**
 * A name safe as a Windows file name: characters Windows forbids become
 * "-", and trailing dots and spaces go (like the backend's rule).
 */
export function fileSafeName(name: string, fallback: string): string {
  const safe = Array.from(name, (c) =>
    c.charCodeAt(0) < 32 || FORBIDDEN.includes(c) ? "-" : c
  )
    .join("")
    .trim()
    .replace(/[. ]+$/, "")
  return safe || fallback
}

/** Asks where to save a project file; `null` when cancelled. */
export async function pickProjectSavePath(
  defaultName: string
): Promise<string | null> {
  return save({ defaultPath: defaultName, filters: [PROJECT_FILTER] })
}

/** Asks for a project file; `null` when cancelled. */
export async function pickProjectFile(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [PROJECT_FILTER],
  })
  return typeof path === "string" ? path : null
}

interface FileDropHandlers {
  /** A single matching file is being dragged over the window (or not). */
  onHover: (over: boolean) => void
  onDrop: (path: string) => void
}

/**
 * Listens for one file with one of `extensions` dropped anywhere on the
 * window. Other drops are ignored. Resolves to the function that stops
 * listening.
 */
export function onFileDrop(
  extensions: ReadonlyArray<string>,
  handlers: FileDropHandlers
): Promise<() => void> {
  const accepts = (paths: Array<string>) =>
    paths.length === 1 && hasExtension(paths[0], extensions)
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload
    if (payload.type === "enter") {
      handlers.onHover(accepts(payload.paths))
    } else if (payload.type === "leave") {
      handlers.onHover(false)
    } else if (payload.type === "drop") {
      handlers.onHover(false)
      if (accepts(payload.paths)) handlers.onDrop(payload.paths[0])
    }
  })
}

/** {@link onFileDrop} for one artwork file (PDF, PNG or JPG). */
export function onArtworkDrop(handlers: FileDropHandlers): Promise<() => void> {
  return onFileDrop(ARTWORK_EXTENSIONS, handlers)
}
