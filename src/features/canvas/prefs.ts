/**
 * Editor conveniences kept on this PC (browser storage): the snap
 * settings, and each wristband's guides. Storage may be unavailable; the
 * defaults apply then.
 */
import { DEFAULT_SNAP, GRID_STEPS_MM, NO_GUIDES } from "./snap"
import type { Guides, SnapSettings } from "./snap"

/** Guide positions kept per axis; persisted values beyond this are cut. */
export const MAX_GUIDES = 1000

const SNAP_KEY = "kemxtri.canvas.snap"
const guidesKey = (wristbandId: string) =>
  `kemxtri.canvas.guides.${wristbandId}`

function read(key: string): unknown {
  try {
    const raw = localStorage.getItem(key)
    return raw === null ? null : (JSON.parse(raw) as unknown)
  } catch {
    return null
  }
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value))
  } catch {
    // Not kept; the editor works the same.
  }
}

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null

export function loadSnap(): SnapSettings {
  const saved = read(SNAP_KEY)
  if (!isRecord(saved)) return DEFAULT_SNAP
  const flag = (name: keyof SnapSettings, fallback: boolean) =>
    typeof saved[name] === "boolean" ? saved[name] : fallback
  const step = saved.gridMm
  return {
    grid: flag("grid", DEFAULT_SNAP.grid),
    objects: flag("objects", DEFAULT_SNAP.objects),
    page: flag("page", DEFAULT_SNAP.page),
    guides: flag("guides", DEFAULT_SNAP.guides),
    showGrid: flag("showGrid", DEFAULT_SNAP.showGrid),
    gridMm: GRID_STEPS_MM.find((s) => s === step) ?? DEFAULT_SNAP.gridMm,
  }
}

export const saveSnap = (settings: SnapSettings) => write(SNAP_KEY, settings)

export function loadGuides(wristbandId: string): Guides {
  const saved = read(guidesKey(wristbandId))
  if (!isRecord(saved)) return NO_GUIDES
  const list = (v: unknown) =>
    Array.isArray(v)
      ? v
          .filter(
            (n): n is number => typeof n === "number" && Number.isFinite(n)
          )
          .slice(0, MAX_GUIDES)
      : []
  return { x: list(saved.x), y: list(saved.y) }
}

export const saveGuides = (wristbandId: string, guides: Guides) =>
  write(guidesKey(wristbandId), {
    x: guides.x.slice(0, MAX_GUIDES),
    y: guides.y.slice(0, MAX_GUIDES),
  })
