import { useState } from "react"
import type { ReactNode } from "react"
import {
  IconChevronDown,
  IconKeyboard,
  IconZoomIn,
  IconZoomOut,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { ButtonGroup } from "@workspace/ui/components/button-group"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Separator } from "@workspace/ui/components/separator"

import { elementLabel } from "./element"
import { ShortcutsDialog } from "./shortcuts-dialog"
import { ToolButton } from "./toolbar"
import type { CanvasEditor } from "./use-canvas-editor"
import { ZOOM_PRESETS, zoomPercent } from "./viewport"
import { useT } from "@/lib/i18n"

/** Row navigation, selection, zoom controls and shortcuts. */
export function StatusBar({
  editor,
  rowNavigation,
}: {
  editor: CanvasEditor
  rowNavigation: ReactNode
}) {
  const t = useT()
  const [shortcuts, setShortcuts] = useState(false)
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
    <div className="flex min-w-0 items-center gap-2 border-t bg-card px-2.5 py-1.5 text-xs text-muted-foreground tabular-nums">
      {rowNavigation}
      <div className="flex min-w-0 flex-1 items-center gap-3 overflow-hidden px-1">
        {summary && <span className="truncate text-foreground">{summary}</span>}
        {hint && (
          <span className="hidden truncate @2xl/editor:inline">{hint}</span>
        )}
      </div>
      <div className="flex shrink-0 items-center gap-1 text-foreground">
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="sm"
                className="w-20 justify-between tabular-nums"
                aria-label={t("canvas.zoomLevel")}
              />
            }
          >
            {t.number(zoomPercent(editor.view), { maximumFractionDigits: 0 })}%
            <IconChevronDown data-icon="inline-end" />
          </DropdownMenuTrigger>
          <DropdownMenuContent side="top" align="end" className="w-60">
            <DropdownMenuGroup>
              <DropdownMenuItem onClick={editor.fitPage}>
                {t("canvas.zoomPage")}
                <DropdownMenuShortcut>Shift+F4</DropdownMenuShortcut>
              </DropdownMenuItem>
              <DropdownMenuItem onClick={editor.fitAll}>
                {t("canvas.zoomAll")}
                <DropdownMenuShortcut>F4</DropdownMenuShortcut>
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={editor.selection.length === 0}
                onClick={editor.fitSelection}
              >
                {t("canvas.zoomSelection")}
                <DropdownMenuShortcut>Shift+F2</DropdownMenuShortcut>
              </DropdownMenuItem>
            </DropdownMenuGroup>
            <DropdownMenuSeparator />
            <DropdownMenuGroup>
              {ZOOM_PRESETS.map((preset) => (
                <DropdownMenuItem
                  key={preset}
                  onClick={() => editor.zoomTo(preset)}
                >
                  {t.number(preset)}%
                </DropdownMenuItem>
              ))}
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
        <ButtonGroup>
          <ToolButton
            variant="outline"
            label={t("canvas.zoomOut")}
            shortcut="Ctrl+−"
            onClick={() => editor.zoomBy(0.8)}
          >
            <IconZoomOut />
          </ToolButton>
          <ToolButton
            variant="outline"
            label={t("canvas.zoomIn")}
            shortcut="Ctrl++"
            onClick={() => editor.zoomBy(1.25)}
          >
            <IconZoomIn />
          </ToolButton>
        </ButtonGroup>
        <Separator
          orientation="vertical"
          className="mx-1 h-5 data-vertical:self-center"
        />
        <ToolButton
          label={t("canvas.shortcuts")}
          onClick={() => setShortcuts(true)}
        >
          <IconKeyboard />
        </ToolButton>
      </div>
      <ShortcutsDialog open={shortcuts} onOpenChange={setShortcuts} />
    </div>
  )
}
