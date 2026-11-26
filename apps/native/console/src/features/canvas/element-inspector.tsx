import { IconAlertTriangle, IconRotate, IconTrash } from "@tabler/icons-react"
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
import { Separator } from "@workspace/ui/components/separator"

import { ColorField } from "./color-field"
import {
  clampElement,
  columnFor,
  hasPaddedPanel,
  paddedPanel,
  rotateQuarter,
} from "./element"
import type { CanvasElement } from "./element"
import { NumberField } from "./number-field"
import { useT } from "@/lib/i18n"

interface ElementInspectorProps {
  element: CanvasElement
  /** The data's column names. */
  columns: ReadonlyArray<string>
  /** What is wrong with the current row's value, if anything. */
  problem: string | null
  onChange: (element: CanvasElement) => void
  onDelete: () => void
  readOnly: boolean
  /** The box follows the text: width and height are not typed. */
  fitted?: boolean
}

/** The selected element's source column, box, rotation, text, color and panel. */
export function ElementInspector({
  element: el,
  columns,
  problem,
  onChange,
  onDelete,
  readOnly,
  fitted = false,
}: ElementInspectorProps) {
  const id = `el-${el.id}`
  const t = useT()
  const set = (patch: Partial<CanvasElement>) => {
    const next = clampElement({ ...el, ...patch })
    if (
      next.panel &&
      el.kind.kind === "qr" &&
      el.kind.caption &&
      next.widthMm !== el.widthMm
    ) {
      const scale = next.widthMm / el.widthMm
      onChange(
        clampElement({
          ...next,
          panel: {
            ...next.panel,
            offsetXMm: next.panel.offsetXMm * scale,
            offsetYMm: next.panel.offsetYMm * scale,
            widthMm: next.panel.widthMm * scale,
            heightMm: next.panel.heightMm * scale,
          },
        })
      )
      return
    }
    if (
      el.panel &&
      (next.widthMm !== el.widthMm || next.heightMm !== el.heightMm) &&
      hasPaddedPanel(el)
    ) {
      next.panel = paddedPanel(
        next.widthMm,
        next.heightMm,
        next.panel ?? el.panel
      )
    }
    onChange(next)
  }
  const bound = columnFor(el, columns)
  const columnItems = [
    ...columns.map((c) => ({ value: c, label: c })),
    ...(bound === null
      ? [
          {
            value: el.column,
            label: t("canvas.missingSuffix", { column: el.column }),
          },
        ]
      : []),
  ]
  const qr = el.kind.kind === "qr"
  const panel = el.panel

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-start justify-between gap-2">
        <div className="flex flex-col gap-1">
          <h3 className="font-heading font-medium">
            {qr ? t("canvas.qrCode") : t("canvas.text")}
          </h3>
          {problem && (
            <p
              className="flex items-center gap-1.5 text-sm text-destructive"
              role="status"
            >
              <IconAlertTriangle className="size-4 shrink-0" />
              {problem}
            </p>
          )}
        </div>
        {!readOnly && (
          <Button variant="ghost" size="sm" onClick={onDelete}>
            <IconTrash data-icon="inline-start" />
            {t("common.delete")}
          </Button>
        )}
      </div>

      <FieldGroup>
        <Field className="min-w-0">
          <FieldLabel htmlFor={`${id}-column`}>
            {t("canvas.sourceColumn")}
          </FieldLabel>
          <Select
            value={bound ?? el.column}
            onValueChange={(value) => {
              if (typeof value === "string") set({ column: value })
            }}
            items={columnItems}
            disabled={readOnly}
          >
            <SelectTrigger id={`${id}-column`} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {columnItems.map((item) => (
                  <SelectItem key={item.value} value={item.value}>
                    {item.label}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Field>
      </FieldGroup>

      <FieldSet className="gap-3">
        <FieldLegend variant="label">{t("canvas.positionSize")}</FieldLegend>
        <div className="grid grid-cols-2 gap-2">
          <NumberField
            id={`${id}-x`}
            label="X"
            unit="mm"
            value={el.xMm}
            disabled={readOnly}
            onChange={(xMm) => set({ xMm })}
          />
          <NumberField
            id={`${id}-y`}
            label="Y"
            unit="mm"
            value={el.yMm}
            disabled={readOnly}
            onChange={(yMm) => set({ yMm })}
          />
          {qr ? (
            <NumberField
              id={`${id}-size`}
              label={t("canvas.size")}
              unit="mm"
              value={el.widthMm}
              disabled={readOnly}
              onChange={(size) => set({ widthMm: size, heightMm: size })}
            />
          ) : (
            <>
              <NumberField
                id={`${id}-w`}
                label={t("canvas.width")}
                unit="mm"
                value={el.widthMm}
                disabled={readOnly || fitted}
                onChange={(widthMm) => set({ widthMm })}
              />
              <NumberField
                id={`${id}-h`}
                label={t("canvas.height")}
                unit="mm"
                value={el.heightMm}
                disabled={readOnly || fitted}
                onChange={(heightMm) => set({ heightMm })}
              />
            </>
          )}
        </div>
        {fitted && (
          <p className="text-xs text-muted-foreground">
            {t("canvas.fitsText")}
          </p>
        )}
        <div className="flex items-end gap-2">
          <NumberField
            id={`${id}-rotation`}
            label={t("canvas.rotation")}
            unit="°"
            digits={2}
            value={el.rotationDeg}
            disabled={readOnly}
            onChange={(rotationDeg) => set({ rotationDeg })}
          />
          <Button
            variant="outline"
            size="icon"
            className="shrink-0"
            aria-label={t("canvas.rotate90")}
            title={t("canvas.rotate90")}
            disabled={readOnly}
            onClick={() => onChange(rotateQuarter(el))}
          >
            <IconRotate aria-hidden />
          </Button>
        </div>
      </FieldSet>

      <Separator />
      <ColorField
        id={`${id}-color`}
        label={t(qr ? "canvas.qrColor" : "canvas.textColor")}
        color={el.color}
        disabled={readOnly}
        onChange={(color) => set({ color })}
      />

      <Separator />
      <FieldSet className="gap-3">
        <Field orientation="horizontal">
          <FieldLabel htmlFor={`${id}-panel`}>
            {t("canvas.background")}
          </FieldLabel>
          <Switch
            id={`${id}-panel`}
            checked={el.panel !== null && !el.panel.hidden}
            disabled={readOnly}
            onCheckedChange={(checked) =>
              set({
                panel: el.panel
                  ? { ...el.panel, hidden: !checked }
                  : checked
                    ? paddedPanel(el.widthMm, el.heightMm)
                    : null,
              })
            }
          />
        </Field>
        {panel && !panel.hidden && (
          <>
            <ColorField
              id={`${id}-background-color`}
              label={t("canvas.backgroundColor")}
              color={panel.color}
              disabled={readOnly}
              onChange={(color) => set({ panel: { ...panel, color } })}
            />
            <div className="grid grid-cols-2 gap-2">
              <NumberField
                id={`${id}-panel-x`}
                label={t("canvas.offsetX")}
                unit="mm"
                value={panel.offsetXMm}
                disabled={readOnly}
                onChange={(offsetXMm) =>
                  set({ panel: { ...panel, offsetXMm } })
                }
              />
              <NumberField
                id={`${id}-panel-y`}
                label={t("canvas.offsetY")}
                unit="mm"
                value={panel.offsetYMm}
                disabled={readOnly}
                onChange={(offsetYMm) =>
                  set({ panel: { ...panel, offsetYMm } })
                }
              />
              <NumberField
                id={`${id}-panel-w`}
                label={t("canvas.panelWidth")}
                unit="mm"
                value={panel.widthMm}
                disabled={readOnly}
                onChange={(widthMm) => set({ panel: { ...panel, widthMm } })}
              />
              <NumberField
                id={`${id}-panel-h`}
                label={t("canvas.panelHeight")}
                unit="mm"
                value={panel.heightMm}
                disabled={readOnly}
                onChange={(heightMm) => set({ panel: { ...panel, heightMm } })}
              />
            </div>
          </>
        )}
      </FieldSet>
    </div>
  )
}
