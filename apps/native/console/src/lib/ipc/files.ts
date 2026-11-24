/**
 * File picking, saving and file drops. Like the generated bindings, this is
 * the only place that talks to Tauri for files.
 */
import { getCurrentWebview } from "@tauri-apps/api/webview"
import { open, save } from "@tauri-apps/plugin-dialog"

const isPdf = (path: string) => path.toLowerCase().endsWith(".pdf")

/** Opens the system file dialog for one PDF; `null` when cancelled. */
export async function pickPdf(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "PDF", extensions: ["pdf"] }],
  })
  return typeof path === "string" ? path : null
}

/** Opens the system file dialog for one code list; `null` when cancelled. */
export async function pickCodeTable(): Promise<string | null> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [
      {
        name: "Code lists",
        extensions: ["csv", "txt", "xlsx", "xls", "ods"],
      },
    ],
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

interface PdfDropHandlers {
  /** A single PDF is being dragged over the window (or not any more). */
  onHover: (over: boolean) => void
  onDrop: (path: string) => void
}

/**
 * Listens for one PDF dropped anywhere on the window. Other drops are
 * ignored. Resolves to the function that stops listening.
 */
export function onPdfDrop(handlers: PdfDropHandlers): Promise<() => void> {
  return getCurrentWebview().onDragDropEvent((event) => {
    const payload = event.payload
    if (payload.type === "enter") {
      handlers.onHover(payload.paths.length === 1 && isPdf(payload.paths[0]))
    } else if (payload.type === "leave") {
      handlers.onHover(false)
    } else if (payload.type === "drop") {
      handlers.onHover(false)
      if (payload.paths.length === 1 && isPdf(payload.paths[0])) {
        handlers.onDrop(payload.paths[0])
      }
    }
  })
}
