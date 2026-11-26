import { useState } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import {
  IconAlertTriangle,
  IconBoxMultiple,
  IconChevronDown,
  IconLayoutAlignBottom,
  IconLayoutAlignCenter,
  IconLayoutAlignLeft,
  IconLayoutAlignMiddle,
  IconLayoutAlignRight,
  IconLayoutAlignTop,
  IconLayoutDistributeHorizontal,
  IconLayoutDistributeVertical,
  IconQrcode,
  IconTrash,
  IconTypography,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Badge } from "@workspace/ui/components/badge"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@workspace/ui/components/collapsible"
import {
  Field,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"
import { cn } from "@workspace/ui/lib/utils"

import { ColorField } from "./color-field"
import { MAX_ELEMENTS, columnFor, elementLabel, sameColor } from "./element"
import type { CanvasElement } from "./element"
import { ElementInspector } from "./element-inspector"
import { NumberField } from "./number-field"
import { boundsOfIds, unitOf } from "./ops"
import { shapeQuery } from "./queries"
import { ToolButton } from "./toolbar"
import type { AlignTarget, CanvasEditor } from "./use-canvas-editor"
import { useT } from "@/lib/i18n"
import { translateMessage } from "@/lib/i18n/error-match"

interface SidePanelProps {
  editor: CanvasEditor
  /** The data's column names. */
  columns: ReadonlyArray<string>
  /** Each element's value for the current row (null: missing column). */
  values: Array<string | null | undefined>
}

/** The editor's tools: Properties of the selection, and the Objects. */
export function SidePanel({ editor, columns, values }: SidePanelProps) {
  const t = useT()
  return (
    <aside
      className="@container/inspector absolute top-3 right-3 z-10 col-start-1 col-end-2 row-start-2 row-end-3 flex max-h-[calc(100%-1.5rem)] w-[clamp(14rem,34cqi,18rem)] max-w-[calc(100%-1.5rem)] flex-col overflow-hidden rounded-xl border bg-card shadow-lg motion-safe:animate-in motion-safe:duration-150 motion-safe:fade-in-0 motion-safe:slide-in-from-right-2"
      aria-label={t("canvas.properties")}
    >
      <Collapsible className="flex max-h-[45%] shrink-0 flex-col border-b">
        <CollapsibleTrigger
          render={
            <Button
              variant="ghost"
              className="group h-9 w-full shrink-0 justify-start rounded-none px-3 focus-visible:z-10 focus-visible:ring-inset"
            />
          }
        >
          <IconBoxMultiple aria-hidden data-icon="inline-start" />
          {t("canvas.objects")}
          <Badge
            variant="secondary"
            className="ml-1 tabular-nums"
            aria-label={t("canvas.ofMax", {
              count: editor.elements.length,
              max: MAX_ELEMENTS,
            })}
          >
            {t.count(editor.elements.length)}/{t.count(MAX_ELEMENTS)}
          </Badge>
          <IconChevronDown
            aria-hidden
            className="ml-auto group-aria-expanded:rotate-180"
            data-icon="inline-end"
          />
        </CollapsibleTrigger>
        <CollapsibleContent className="max-h-36 min-h-0 overflow-y-auto border-t bg-muted/20 p-2">
          <ObjectList editor={editor} columns={columns} />
        </CollapsibleContent>
      </Collapsible>
      <h2 className="shrink-0 border-b px-3 py-2 font-heading text-sm font-medium">
        {t("canvas.properties")}
      </h2>
      <div className="min-h-0 flex-1 overflow-y-auto px-3 py-3">
        <Properties editor={editor} columns={columns} values={values} />
      </div>
    </aside>
  )
}

function Properties({ editor, columns, values }: SidePanelProps) {
  const { selected, readOnly } = editor
  const only = selected[0]
  return (
    <div className="flex flex-col gap-3">
      <div className="border-b pb-3">
        <ArrangeSection editor={editor} />
      </div>
      {selected.length === 1 ? (
        <SelectedInspector
          key={only.id}
          element={only}
          value={values[editor.elements.indexOf(only)]}
          columns={columns}
          onChange={editor.updateOne}
          onDelete={editor.remove}
          readOnly={readOnly}
          fitted={editor.fitsText(only)}
        />
      ) : (
        <MultiProperties editor={editor} />
      )}
    </div>
  )
}

/** The inspector with the engine's verdict on the current row's value. */
function SelectedInspector({
  element,
  value,
  ...props
}: {
  element: CanvasElement
  /** null: the column is missing; undefined: the row is loading. */
  value: string | null | undefined
  columns: ReadonlyArray<string>
  onChange: (element: CanvasElement) => void
  onDelete: () => void
  readOnly: boolean
  fitted: boolean
}) {
  const shape = useQuery({
    ...shapeQuery(element, value ?? ""),
    enabled: typeof value === "string",
  })
  const t = useT()
  const problem =
    value === null
      ? t("canvas.notInData", { column: element.column })
      : shape.data?.problem
        ? translateMessage(shape.data.problem, t)
        : null
  return <ElementInspector element={element} problem={problem} {...props} />
}

/** Several objects: where they are, their color, group or not. */
function MultiProperties({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const { selected, readOnly } = editor
  const bounds = boundsOfIds(editor.elements, editor.selection)
  const [first] = selected
  const groups = new Set(selected.map((e) => e.group))
  const oneGroup = groups.size === 1 && first.group !== null
  const sharedColor = selected.every((e) => sameColor(e.color, first.color))
    ? first.color
    : null
  const hasQr = selected.some((e) => e.kind.kind === "qr")
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-start justify-between gap-2">
        <h3 className="font-heading font-medium">
          {oneGroup
            ? t("canvas.groupOf", { count: selected.length })
            : t("canvas.objectsCount", { count: selected.length })}
        </h3>
        {!readOnly && (
          <Button variant="ghost" size="sm" onClick={editor.remove}>
            <IconTrash data-icon="inline-start" />
            {t("common.delete")}
          </Button>
        )}
      </div>
      {bounds && (
        <FieldSet>
          <FieldLegend variant="label">{t("canvas.positionSize")}</FieldLegend>
          <div className="grid grid-cols-2 gap-3">
            <NumberField
              id="selection-x"
              label="X"
              unit="mm"
              value={bounds.x}
              disabled={readOnly}
              onChange={(x) => editor.moveSelectionTo(x, null)}
            />
            <NumberField
              id="selection-y"
              label="Y"
              unit="mm"
              value={bounds.y}
              disabled={readOnly}
              onChange={(y) => editor.moveSelectionTo(null, y)}
            />
          </div>
          <p className="text-sm text-muted-foreground tabular-nums">
            {t("canvas.boundsSize", {
              width: t.number(bounds.width, { maximumFractionDigits: 2 }),
              height: t.number(bounds.height, { maximumFractionDigits: 2 }),
            })}
          </p>
        </FieldSet>
      )}
      <ColorField
        key={sharedColor ? "shared" : "mixed"}
        id="selection-color"
        label={t(
          !hasQr
            ? "canvas.textColor"
            : selected.every((e) => e.kind.kind === "qr")
              ? "canvas.qrColor"
              : "canvas.color"
        )}
        color={sharedColor ?? first.color}
        disabled={readOnly}
        onChange={editor.setColor}
      />
    </div>
  )
}

function IconRow({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-1">{children}</div>
}

/** Align and distribute the selection. */
function ArrangeSection({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const several = editor.unitCount > 1
  const [chosen, setChosen] = useState<AlignTarget>("selection")
  const to: AlignTarget = several ? chosen : "wristband"
  const locked = editor.readOnly
  const align = [
    ["left", IconLayoutAlignLeft, "canvas.align.left", "L"],
    ["centerX", IconLayoutAlignCenter, "canvas.align.centerX", "C"],
    ["right", IconLayoutAlignRight, "canvas.align.right", "R"],
    ["top", IconLayoutAlignTop, "canvas.align.top", "T"],
    ["centerY", IconLayoutAlignMiddle, "canvas.align.centerY", "E"],
    ["bottom", IconLayoutAlignBottom, "canvas.align.bottom", "B"],
  ] as const

  return (
    <FieldSet disabled={locked}>
      <FieldLegend variant="label">{t("canvas.arrange")}</FieldLegend>
      <FieldGroup className="gap-3">
        <Field>
          <FieldLabel id="align-to">{t("canvas.alignTo")}</FieldLabel>
          <ToggleGroup
            aria-labelledby="align-to"
            variant="outline"
            size="sm"
            value={[to]}
            disabled={locked}
            onValueChange={(next: Array<unknown>) => {
              const value = next[0]
              if (value === "selection" || value === "wristband") {
                setChosen(value)
              }
            }}
          >
            <ToggleGroupItem value="selection" disabled={!several}>
              {t("canvas.toSelection")}
            </ToggleGroupItem>
            <ToggleGroupItem value="wristband">
              {t("canvas.wristband")}
            </ToggleGroupItem>
          </ToggleGroup>
          <IconRow>
            {align.map(([edge, Icon, label, key]) => (
              <ToolButton
                key={edge}
                label={t(label)}
                shortcut={key}
                disabled={locked}
                onClick={() => editor.align(edge, to)}
              >
                <Icon />
              </ToolButton>
            ))}
          </IconRow>
        </Field>
        <Field>
          <FieldLabel>{t("canvas.distribute")}</FieldLabel>
          <IconRow>
            <ToolButton
              label={t("canvas.distributeX")}
              disabled={locked || editor.unitCount < 3}
              onClick={() => editor.distribute("x")}
            >
              <IconLayoutDistributeVertical />
            </ToolButton>
            <ToolButton
              label={t("canvas.distributeY")}
              disabled={locked || editor.unitCount < 3}
              onClick={() => editor.distribute("y")}
            >
              <IconLayoutDistributeHorizontal />
            </ToolButton>
          </IconRow>
        </Field>
      </FieldGroup>
    </FieldSet>
  )
}

/** Every element, top first; groups with their members. */
function ObjectList({
  editor,
  columns,
}: {
  editor: CanvasEditor
  columns: ReadonlyArray<string>
}) {
  const t = useT()
  const { elements, selection } = editor
  if (elements.length === 0) {
    return (
      <p className="p-2 text-sm text-muted-foreground">
        {t("canvas.noObjects")}
      </p>
    )
  }
  const pick = (
    ids: Array<string>,
    event: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }
  ) => {
    if (event.shiftKey || event.ctrlKey || event.metaKey) {
      const all = ids.every((id) => selection.includes(id))
      editor.select(
        all
          ? selection.filter((id) => !ids.includes(id))
          : [...selection, ...ids.filter((id) => !selection.includes(id))]
      )
    } else {
      editor.select(ids)
    }
  }
  // Top first: reverse the stacking order, groups kept together.
  const rows: Array<ReactNode> = []
  const seen = new Set<string>()
  for (const el of [...elements].reverse()) {
    if (el.group === null) {
      rows.push(
        <ObjectRow
          key={el.id}
          element={el}
          columns={columns}
          selected={selection.includes(el.id)}
          onPick={(event) => pick([el.id], event)}
        />
      )
      continue
    }
    if (seen.has(el.group)) continue
    seen.add(el.group)
    const members = unitOf(elements, el.id)
    const memberEls = [...elements]
      .reverse()
      .filter((e) => members.includes(e.id))
    const whole = members.every((id) => selection.includes(id))
    rows.push(
      <li key={el.group} className="flex flex-col">
        <button
          type="button"
          aria-pressed={whole}
          onClick={(event) => pick(members, event)}
          className={cn(
            "flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted",
            whole && "bg-primary/10 hover:bg-primary/15"
          )}
        >
          <IconBoxMultiple className="size-4 shrink-0 text-muted-foreground" />
          <span className="truncate font-medium">
            {t("canvas.groupOf", { count: members.length })}
          </span>
        </button>
        <ul className="ml-4 flex flex-col border-l pl-1">
          {memberEls.map((member) => (
            <ObjectRow
              key={member.id}
              element={member}
              columns={columns}
              selected={selection.includes(member.id)}
              onPick={(event) =>
                // A member alone, as Ctrl+click on the canvas.
                event.shiftKey
                  ? pick([member.id], event)
                  : editor.select([member.id])
              }
            />
          ))}
        </ul>
      </li>
    )
  }
  return (
    <ul className="flex flex-col gap-0.5" aria-label={t("canvas.objects")}>
      {rows}
    </ul>
  )
}

function ObjectRow({
  element,
  columns,
  selected,
  onPick,
}: {
  element: CanvasElement
  columns: ReadonlyArray<string>
  selected: boolean
  onPick: (event: {
    shiftKey: boolean
    ctrlKey: boolean
    metaKey: boolean
  }) => void
}) {
  const t = useT()
  const missing = columnFor(element, columns) === null
  const Icon = element.kind.kind === "qr" ? IconQrcode : IconTypography
  return (
    <li>
      <button
        type="button"
        aria-pressed={selected}
        onClick={onPick}
        className={cn(
          "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm hover:bg-muted",
          selected && "bg-primary/10 hover:bg-primary/15"
        )}
      >
        <Icon className="size-4 shrink-0 text-muted-foreground" />
        <span className="truncate">{elementLabel(element, t)}</span>
        {missing && (
          <IconAlertTriangle
            className="ml-auto size-4 shrink-0 text-destructive"
            aria-label={t("canvas.notInData", { column: element.column })}
          />
        )}
      </button>
    </li>
  )
}
