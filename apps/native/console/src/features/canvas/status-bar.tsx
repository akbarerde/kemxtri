import { elementLabel } from "./element"
import type { Point } from "./geometry"
import type { CanvasEditor } from "./use-canvas-editor"
import { zoomPercent } from "./viewport"
import { useT } from "@/lib/i18n"

/** The pointer's position, the selection and the zoom. */
export function StatusBar({
  editor,
  pointer,
}: {
  editor: CanvasEditor
  pointer: Point | null
}) {
  const t = useT()
  const mm = (v: number) =>
    t.number(v, { minimumFractionDigits: 2, maximumFractionDigits: 2 })
  const { selected, mode, readOnly } = editor
  const [first] = selected
  const groups = new Set(selected.map((e) => e.group))
  const summary =
    selected.length === 0
      ? null
      : selected.length === 1
        ? elementLabel(first, t)
        : groups.size === 1 && first.group !== null
          ? t("canvas.groupOf", { count: selected.length })
          : t("canvas.objectsCount", { count: selected.length })
  const hint =
    selected.length === 0 || readOnly
      ? null
      : mode === "scale"
        ? t("canvas.clickToRotate")
        : t("canvas.clickToScale")
  return (
    <div className="col-span-2 flex min-w-0 items-center gap-4 border-t bg-card px-3 text-xs text-muted-foreground tabular-nums">
      <span className="w-24 shrink-0">
        X {pointer ? `${mm(pointer.x)} mm` : "—"}
      </span>
      <span className="w-24 shrink-0">
        Y {pointer ? `${mm(pointer.y)} mm` : "—"}
      </span>
      {summary && <span className="truncate text-foreground">{summary}</span>}
      {hint && (
        <span className="hidden truncate @2xl/editor:inline">{hint}</span>
      )}
      <span className="ml-auto shrink-0">
        {t.number(zoomPercent(editor.view), { maximumFractionDigits: 0 })}%
      </span>
    </div>
  )
}
