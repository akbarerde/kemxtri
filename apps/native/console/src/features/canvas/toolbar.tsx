import { useState } from "react"
import type { ReactNode } from "react"
import {
  IconArrowBackUp,
  IconArrowForwardUp,
  IconChevronDown,
  IconDeviceFloppy,
  IconEye,
  IconKeyboard,
  IconMagnet,
  IconZoomIn,
  IconZoomOut,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Kbd } from "@workspace/ui/components/kbd"
import { Separator } from "@workspace/ui/components/separator"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { AddElementMenu } from "./add-element-menu"
import { RowNavigator } from "./row-navigator"
import { ShortcutsDialog } from "./shortcuts-dialog"
import { GRID_STEPS_MM } from "./snap"
import type { CanvasEditor } from "./use-canvas-editor"
import { ZOOM_PRESETS, zoomPercent } from "./viewport"
import type { ColumnDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

/** An icon button with its name (and shortcut) in a tooltip. */
export function ToolButton({
  label,
  shortcut,
  onClick,
  disabled,
  children,
}: {
  label: string
  shortcut?: string
  onClick: () => void
  disabled?: boolean
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={label}
            disabled={disabled}
            onClick={onClick}
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent>
        {label}
        {shortcut && <Kbd className="ml-1.5">{shortcut}</Kbd>}
      </TooltipContent>
    </Tooltip>
  )
}

interface ToolbarProps {
  editor: CanvasEditor
  columns: ReadonlyArray<ColumnDto>
  rowNo: number
  total: number
  onRowChange: (rowNo: number) => void
  /** Opens the Preview of the saved canvas; null before the first save. */
  onPreview: (() => void) | null
}

/** Add, undo, snapping, zoom and the shortcuts; the row, Preview and Save. */
export function Toolbar({
  editor,
  columns,
  rowNo,
  total,
  onRowChange,
  onPreview,
}: ToolbarProps) {
  const t = useT()
  const [shortcuts, setShortcuts] = useState(false)
  const { snap, setSnap, readOnly } = editor
  const percent = zoomPercent(editor.view)

  return (
    <div className="flex flex-wrap items-center gap-1 border-b px-2 py-1.5">
      <AddElementMenu
        columns={columns}
        onAdd={editor.add}
        disabled={readOnly}
      />
      <Separator orientation="vertical" className="mx-1 h-5" />
      <ToolButton
        label={t("canvas.undo")}
        shortcut="Ctrl+Z"
        onClick={editor.undo}
        disabled={readOnly || !editor.canUndo}
      >
        <IconArrowBackUp />
      </ToolButton>
      <ToolButton
        label={t("canvas.redo")}
        shortcut="Ctrl+Y"
        onClick={editor.redo}
        disabled={readOnly || !editor.canRedo}
      >
        <IconArrowForwardUp />
      </ToolButton>
      <Separator orientation="vertical" className="mx-1 h-5" />

      <DropdownMenu>
        <DropdownMenuTrigger render={<Button variant="ghost" size="sm" />}>
          <IconMagnet data-icon="inline-start" />
          {t("canvas.snap")}
          <IconChevronDown data-icon="inline-end" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-60">
          <DropdownMenuGroup>
            <DropdownMenuLabel>{t("canvas.snapTo")}</DropdownMenuLabel>
            <DropdownMenuCheckboxItem
              checked={snap.objects}
              onCheckedChange={(objects) => setSnap({ objects })}
            >
              {t("canvas.snapObjects")}
            </DropdownMenuCheckboxItem>
            <DropdownMenuCheckboxItem
              checked={snap.page}
              onCheckedChange={(page) => setSnap({ page })}
            >
              {t("canvas.snapPage")}
            </DropdownMenuCheckboxItem>
            <DropdownMenuCheckboxItem
              checked={snap.guides}
              onCheckedChange={(guides) => setSnap({ guides })}
            >
              {t("canvas.snapGuides")}
            </DropdownMenuCheckboxItem>
            <DropdownMenuCheckboxItem
              checked={snap.grid}
              onCheckedChange={(grid) => setSnap({ grid })}
            >
              {t("canvas.snapGrid")}
            </DropdownMenuCheckboxItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuCheckboxItem
              checked={snap.showGrid}
              onCheckedChange={(showGrid) => setSnap({ showGrid })}
            >
              {t("canvas.showGrid")}
            </DropdownMenuCheckboxItem>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                {t("canvas.gridSpacing")}
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <DropdownMenuRadioGroup
                  value={snap.gridMm}
                  onValueChange={(value: number) => setSnap({ gridMm: value })}
                >
                  {GRID_STEPS_MM.map((step) => (
                    <DropdownMenuRadioItem key={step} value={step}>
                      {t.number(step)} mm
                    </DropdownMenuRadioItem>
                  ))}
                </DropdownMenuRadioGroup>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuItem
              disabled={
                editor.guides.x.length === 0 && editor.guides.y.length === 0
              }
              onClick={() => editor.setGuides({ x: [], y: [] })}
            >
              {t("canvas.clearGuides")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <p className="px-2 py-1.5 text-xs text-muted-foreground">
            {t("canvas.snapHint")}
          </p>
        </DropdownMenuContent>
      </DropdownMenu>

      <Separator orientation="vertical" className="mx-1 h-5" />
      <ToolButton
        label={t("canvas.zoomOut")}
        shortcut="Ctrl+−"
        onClick={() => editor.zoomBy(0.8)}
      >
        <IconZoomOut />
      </ToolButton>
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
          {t.number(percent, { maximumFractionDigits: 0 })}%
          <IconChevronDown data-icon="inline-end" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-60">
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
      <ToolButton
        label={t("canvas.zoomIn")}
        shortcut="Ctrl++"
        onClick={() => editor.zoomBy(1.25)}
      >
        <IconZoomIn />
      </ToolButton>
      <Separator orientation="vertical" className="mx-1 h-5" />
      <ToolButton
        label={t("canvas.shortcuts")}
        onClick={() => setShortcuts(true)}
      >
        <IconKeyboard />
      </ToolButton>

      <div className="ml-auto flex flex-wrap items-center gap-2">
        <RowNavigator rowNo={rowNo} total={total} onChange={onRowChange} />
        <Button
          variant="outline"
          disabled={onPreview === null}
          onClick={() => onPreview?.()}
        >
          <IconEye data-icon="inline-start" />
          {t("canvas.preview")}
        </Button>
        {!readOnly && (
          <>
            {editor.dirty && (
              <span className="text-sm text-muted-foreground">
                {t("canvas.unsaved")}
              </span>
            )}
            <Button
              disabled={!editor.dirty || editor.saving}
              onClick={editor.save}
            >
              {editor.saving ? (
                <Spinner data-icon="inline-start" />
              ) : (
                <IconDeviceFloppy data-icon="inline-start" />
              )}
              {t("common.save")}
            </Button>
          </>
        )}
      </div>
      <ShortcutsDialog open={shortcuts} onOpenChange={setShortcuts} />
    </div>
  )
}
