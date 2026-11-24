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

/** Opens the system file dialog for one PDF; `null` when cancelled. */
export async function pickPdf(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "PDF", extensions: ["pdf"] }],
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

/** Asks where to save a CSV file; `null` when cancelled. */
export async function pickCsvSavePath(
  defaultName: string
): Promise<string | null> {
  return save({
    defaultPath: defaultName,
    filters: [{ name: "CSV", extensions: ["csv"] }],
  })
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

/** {@link onFileDrop} for one PDF. */
export function onPdfDrop(handlers: FileDropHandlers): Promise<() => void> {
  return onFileDrop(["pdf"], handlers)
}
