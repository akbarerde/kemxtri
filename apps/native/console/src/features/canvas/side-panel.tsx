import { useState } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import {
  IconAlertTriangle,
  IconBoxMultiple,
  IconCopy,
  IconLayoutAlignBottom,
  IconLayoutAlignCenter,
  IconLayoutAlignLeft,
  IconLayoutAlignMiddle,
  IconLayoutAlignRight,
  IconLayoutAlignTop,
  IconLayoutDistributeHorizontal,
  IconLayoutDistributeVertical,
  IconArrowBarToDown,
  IconArrowBarToUp,
  IconArrowDown,
  IconArrowUp,
  IconQrcode,
  IconTrash,
  IconTypography,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Switch } from "@workspace/ui/components/switch"
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@workspace/ui/components/tabs"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"
import { cn } from "@workspace/ui/lib/utils"

import { ColorField } from "./color-field"
import {
  BAND_HEIGHT_MM,
  BAND_WIDTH_MM,
  MAX_ELEMENTS,
  columnFor,
  elementLabel,
  sameColor,
} from "./element"
import type { CanvasElement } from "./element"
import { ElementInspector } from "./element-inspector"
import { NumberField } from "./number-field"
import { boundsOfIds, unitOf } from "./ops"
import { shapeQuery } from "./queries"
import { GRID_STEPS_MM } from "./snap"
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
    <aside className="flex min-h-0 flex-col border-l bg-card">
      <Tabs defaultValue="properties" className="min-h-0 flex-1 gap-0">
        <div className="border-b p-2">
          <TabsList className="w-full">
            <TabsTrigger value="properties">
              {t("canvas.properties")}
            </TabsTrigger>
            <TabsTrigger value="objects">
              {t("canvas.objects")}
              <span className="text-muted-foreground tabular-nums">
                {editor.elements.length}
              </span>
            </TabsTrigger>
          </TabsList>
        </div>
        <TabsContent value="properties" className="min-h-0 overflow-y-auto p-4">
          <Properties editor={editor} columns={columns} values={values} />
        </TabsContent>
        <TabsContent value="objects" className="min-h-0 overflow-y-auto p-2">
          <ObjectList editor={editor} columns={columns} />
        </TabsContent>
      </Tabs>
    </aside>
  )
}

function Properties({ editor, columns, values }: SidePanelProps) {
  const { selected, readOnly } = editor
  if (selected.length === 0) return <WristbandProperties editor={editor} />
  const only = selected[0]
  return (
    <div className="flex flex-col gap-6">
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
      <ArrangeSection editor={editor} />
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

/** Nothing selected: the wristband and the view settings. */
function WristbandProperties({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const { snap, setSnap, wristband } = editor
  const rows: Array<[string, string]> = [
    [
      t("canvas.size"),
      `${t.number(BAND_WIDTH_MM)} × ${t.number(BAND_HEIGHT_MM)} mm`,
    ],
    [
      t("wristband.securityCut"),
      wristband.securityCut === "left" ? t("common.left") : t("common.right"),
    ],
    [
      t("canvas.objects"),
      t("canvas.ofMax", { count: editor.elements.length, max: MAX_ELEMENTS }),
    ],
  ]
  const switches: Array<[keyof typeof snap, string]> = [
    ["objects", t("canvas.snapObjects")],
    ["page", t("canvas.snapPage")],
    ["guides", t("canvas.snapGuides")],
    ["grid", t("canvas.snapGrid")],
    ["showGrid", t("canvas.showGrid")],
  ]
  return (
    <div className="flex flex-col gap-6">
      <section className="flex flex-col gap-3">
        <h3 className="font-heading font-medium">{t("canvas.wristband")}</h3>
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
          {rows.map(([label, value]) => (
            <div key={label} className="contents">
              <dt className="text-muted-foreground">{label}</dt>
              <dd className="tabular-nums">{value}</dd>
            </div>
          ))}
        </dl>
        <p className="text-sm text-muted-foreground">
          {editor.elements.length === 0
            ? t("canvas.hintEmpty")
            : t("canvas.hintSelect")}
        </p>
      </section>
      <FieldSet>
        <FieldLegend variant="label">{t("canvas.snapAndGrid")}</FieldLegend>
        <FieldGroup className="gap-3">
          {switches.map(([key, label]) => (
            <Field key={key} orientation="horizontal">
              <Switch
                id={`snap-${key}`}
                checked={snap[key] === true}
                onCheckedChange={(checked) => setSnap({ [key]: checked })}
              />
              <FieldLabel htmlFor={`snap-${key}`}>{label}</FieldLabel>
            </Field>
          ))}
          <Field>
            <FieldLabel htmlFor="grid-spacing">
              {t("canvas.gridSpacing")}
            </FieldLabel>
            <Select
              value={snap.gridMm}
              onValueChange={(value) => {
                if (typeof value === "number") setSnap({ gridMm: value })
              }}
              items={GRID_STEPS_MM.map((step) => ({
                value: step,
                label: `${t.number(step)} mm`,
              }))}
            >
              <SelectTrigger id="grid-spacing" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {GRID_STEPS_MM.map((step) => (
                    <SelectItem key={step} value={step}>
                      {t.number(step)} mm
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          </Field>
          <div className="flex items-center justify-between gap-2 text-sm">
            <span className="text-muted-foreground">
              {t("canvas.guidesCount", {
                count: editor.guides.x.length + editor.guides.y.length,
              })}
            </span>
            <Button
              variant="outline"
              size="sm"
              disabled={
                editor.guides.x.length === 0 && editor.guides.y.length === 0
              }
              onClick={() => editor.setGuides({ x: [], y: [] })}
            >
              {t("canvas.clearGuides")}
            </Button>
          </div>
        </FieldGroup>
      </FieldSet>
    </div>
  )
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
  return (
    <div className="flex flex-col gap-6">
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

/** Align, distribute, order, group and copy the selection. */
function ArrangeSection({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const several = editor.unitCount > 1
  const [chosen, setChosen] = useState<AlignTarget>("selection")
  const to: AlignTarget = several ? chosen : "wristband"
  const locked = editor.readOnly
  const grouped = editor.selected.some((e) => e.group !== null)
  const align = [
    ["left", IconLayoutAlignLeft, "canvas.align.left", "L"],
    ["centerX", IconLayoutAlignCenter, "canvas.align.centerX", "C"],
    ["right", IconLayoutAlignRight, "canvas.align.right", "R"],
    ["top", IconLayoutAlignTop, "canvas.align.top", "T"],
    ["centerY", IconLayoutAlignMiddle, "canvas.align.centerY", "E"],
    ["bottom", IconLayoutAlignBottom, "canvas.align.bottom", "B"],
  ] as const
  const order = [
    ["front", IconArrowBarToUp, "canvas.toFront", "Shift+PgUp"],
    ["forward", IconArrowUp, "canvas.forward", "Ctrl+PgUp"],
    ["backward", IconArrowDown, "canvas.backward", "Ctrl+PgDn"],
    ["back", IconArrowBarToDown, "canvas.toBack", "Shift+PgDn"],
  ] as const

  return (
    <FieldSet disabled={locked}>
      <FieldLegend variant="label">{t("canvas.arrange")}</FieldLegend>
      <FieldGroup className="gap-4">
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
        <Field>
          <FieldLabel>{t("canvas.order")}</FieldLabel>
          <IconRow>
            {order.map(([how, Icon, label, key]) => (
              <ToolButton
                key={how}
                label={t(label)}
                shortcut={key}
                disabled={locked}
                onClick={() => editor.order(how)}
              >
                <Icon />
              </ToolButton>
            ))}
          </IconRow>
        </Field>
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={locked || editor.unitCount < 2}
            onClick={editor.group}
          >
            <IconBoxMultiple data-icon="inline-start" />
            {t("canvas.group")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={locked || !grouped}
            onClick={editor.ungroup}
          >
            {t("canvas.ungroup")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={locked}
            onClick={editor.duplicate}
          >
            <IconCopy data-icon="inline-start" />
            {t("canvas.duplicate")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={locked}
            onClick={editor.centerOnPage}
          >
            {t("canvas.centerOnWristband")}
          </Button>
        </div>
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
    <div className="flex flex-col gap-2">
      <ul className="flex flex-col gap-0.5" aria-label={t("canvas.objects")}>
        {rows}
      </ul>
      <p className="px-2 text-xs text-muted-foreground">
        {t("canvas.ofMax", { count: elements.length, max: MAX_ELEMENTS })}
      </p>
    </div>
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
