import type { ReactNode } from "react"
import {
  IconArrowBackUp,
  IconArrowForwardUp,
  IconEye,
  IconGridPattern,
  IconMagnet,
  IconTrash,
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
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Kbd } from "@workspace/ui/components/kbd"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Separator } from "@workspace/ui/components/separator"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { AddElementMenu } from "./add-element-menu"
import { columnFor } from "./element"
import { GRID_STEPS_MM } from "./snap"
import { TextProperties } from "./text-properties"
import type { CanvasEditor } from "./use-canvas-editor"
import type { ColumnDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

/** An icon button with its name (and shortcut) in a tooltip. */
export function ToolButton({
  label,
  shortcut,
  onClick,
  disabled,
  variant = "ghost",
  children,
}: {
  label: string
  shortcut?: string
  onClick: () => void
  disabled?: boolean
  variant?: "ghost" | "outline"
  children: ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <Button
            variant={variant}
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
  onPreview: () => void
  lockAction: ReactNode
}

/** Canvas tools, row navigation and Preview. */
export function Toolbar({
  editor,
  columns,
  onPreview,
  lockAction,
}: ToolbarProps) {
  const t = useT()
  const { snap, setSnap, readOnly } = editor

  return (
    <div className="flex flex-wrap items-center gap-2 border-b p-2">
      <div className="flex shrink-0 items-center gap-1">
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
        <Separator
          orientation="vertical"
          className="mx-1 h-5 data-vertical:self-center"
        />
        <AddElementMenu
          columns={columns}
          onAdd={editor.add}
          disabled={readOnly}
        />
        {editor.selected.length === 1 && (
          <SourceColumn editor={editor} columns={columns} />
        )}
        {editor.selected.length > 0 && (
          <ToolButton
            label={t("common.delete")}
            shortcut="Delete"
            onClick={editor.remove}
            disabled={readOnly}
          >
            <IconTrash aria-hidden />
          </ToolButton>
        )}
        <Separator
          orientation="vertical"
          className="mx-1 h-5 data-vertical:self-center"
        />
      </div>

      <div className="flex shrink-0 items-center gap-1">
        <TextProperties editor={editor} />
        <DropdownMenu>
          <Tooltip>
            <TooltipTrigger
              render={
                <DropdownMenuTrigger
                  render={<Button variant="ghost" size="icon-sm" />}
                />
              }
              aria-label={t("canvas.snapSettings")}
            >
              <IconMagnet aria-hidden />
            </TooltipTrigger>
            <TooltipContent>{t("canvas.snapSettings")}</TooltipContent>
          </Tooltip>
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

        <DropdownMenu>
          <Tooltip>
            <TooltipTrigger
              render={
                <DropdownMenuTrigger
                  render={<Button variant="ghost" size="icon-sm" />}
                />
              }
              aria-label={t("canvas.gridSettings")}
            >
              <IconGridPattern aria-hidden />
            </TooltipTrigger>
            <TooltipContent>{t("canvas.gridSettings")}</TooltipContent>
          </Tooltip>
          <DropdownMenuContent align="start" className="w-52">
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
                    onValueChange={(value: number) =>
                      setSnap({ gridMm: value })
                    }
                  >
                    {GRID_STEPS_MM.map((step) => (
                      <DropdownMenuRadioItem key={step} value={step}>
                        {t.number(step)} mm
                      </DropdownMenuRadioItem>
                    ))}
                  </DropdownMenuRadioGroup>
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            </DropdownMenuGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      <div className="ml-auto flex shrink-0 items-center gap-1">
        <Tooltip>
          <TooltipTrigger
            render={
              <Button
                variant="outline"
                size="icon-sm"
                className="shrink-0"
                onClick={onPreview}
              />
            }
            aria-label={t("canvas.preview")}
          >
            <IconEye aria-hidden />
          </TooltipTrigger>
          <TooltipContent>{t("canvas.preview")}</TooltipContent>
        </Tooltip>
        {lockAction}
      </div>
    </div>
  )
}

function SourceColumn({
  editor,
  columns,
}: {
  editor: CanvasEditor
  columns: ReadonlyArray<ColumnDto>
}) {
  const t = useT()
  const [element] = editor.selected
  const names = columns.map((column) => column.name)
  const bound = columnFor(element, names)
  const items = names.map((name) => ({ value: name, label: name }))
  if (bound === null) {
    items.push({
      value: element.column,
      label: t("canvas.missingSuffix", { column: element.column }),
    })
  }
  const label = t("canvas.sourceColumn")

  return (
    <Select
      value={bound ?? element.column}
      items={items}
      disabled={editor.readOnly}
      onValueChange={(column) => {
        if (typeof column === "string" && names.includes(column)) {
          editor.updateOne({ ...element, column })
        }
      }}
    >
      <SelectTrigger
        id={`el-${element.id}-column`}
        size="sm"
        className="w-28 text-xs @3xl/editor:w-36"
        aria-label={label}
        title={label}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectGroup>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value} className="text-xs">
              {item.label}
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  )
}
