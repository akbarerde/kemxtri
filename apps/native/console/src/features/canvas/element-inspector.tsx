import {
  IconAlertTriangle,
  IconAlignCenter,
  IconAlignLeft,
  IconAlignRight,
  IconRotate,
  IconTrash,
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
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { ColorField } from "./color-field"
import { clampElement, columnFor, rotateQuarter } from "./element"
import type { Align, CanvasElement, Font } from "./element"
import { NumberField } from "./number-field"
import { useT } from "@/lib/i18n"

const FONTS: Array<{ value: Font; label: string }> = [
  { value: "geistMonoBold", label: "Geist Mono Bold" },
  { value: "geistBold", label: "Geist Bold" },
]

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
  const set = (patch: Partial<CanvasElement>) =>
    onChange(clampElement({ ...el, ...patch }))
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

  return (
    <div className="flex flex-col gap-6">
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
        <Field>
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

      <FieldSet>
        <FieldLegend variant="label">{t("canvas.positionSize")}</FieldLegend>
        <div className="grid grid-cols-2 gap-3">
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
          <p className="text-sm text-muted-foreground">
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
            disabled={readOnly}
            onClick={() => onChange(rotateQuarter(el))}
          >
            <IconRotate data-icon="inline-start" />
            {t("canvas.rotate90")}
          </Button>
        </div>
      </FieldSet>

      {el.kind.kind === "text" && (
        <TextFields
          id={id}
          font={el.kind.font}
          sizePt={el.kind.sizePt}
          align={el.kind.align}
          readOnly={readOnly}
          onChange={(kind) => set({ kind: { kind: "text", ...kind } })}
        />
      )}

      <ColorField
        key={el.id}
        id={`${id}-color`}
        color={el.color}
        disabled={readOnly}
        onChange={(color) => set({ color })}
      />

      <FieldSet>
        <Field orientation="horizontal">
          <Switch
            id={`${id}-panel`}
            checked={el.panel !== null}
            disabled={readOnly}
            onCheckedChange={(checked) =>
              set({
                panel: checked
                  ? {
                      offsetXMm: -1,
                      offsetYMm: -1,
                      widthMm: el.widthMm + 2,
                      heightMm: el.heightMm + 2,
                    }
                  : null,
              })
            }
          />
          <FieldLabel htmlFor={`${id}-panel`}>
            {t("canvas.whitePanel")}
          </FieldLabel>
        </Field>
        {el.panel && (
          <div className="grid grid-cols-2 gap-3">
            <NumberField
              id={`${id}-panel-x`}
              label={t("canvas.offsetX")}
              unit="mm"
              value={el.panel.offsetXMm}
              disabled={readOnly}
              onChange={(offsetXMm) =>
                el.panel && set({ panel: { ...el.panel, offsetXMm } })
              }
            />
            <NumberField
              id={`${id}-panel-y`}
              label={t("canvas.offsetY")}
              unit="mm"
              value={el.panel.offsetYMm}
              disabled={readOnly}
              onChange={(offsetYMm) =>
                el.panel && set({ panel: { ...el.panel, offsetYMm } })
              }
            />
            <NumberField
              id={`${id}-panel-w`}
              label={t("canvas.panelWidth")}
              unit="mm"
              value={el.panel.widthMm}
              disabled={readOnly}
              onChange={(widthMm) =>
                el.panel && set({ panel: { ...el.panel, widthMm } })
              }
            />
            <NumberField
              id={`${id}-panel-h`}
              label={t("canvas.panelHeight")}
              unit="mm"
              value={el.panel.heightMm}
              disabled={readOnly}
              onChange={(heightMm) =>
                el.panel && set({ panel: { ...el.panel, heightMm } })
              }
            />
          </div>
        )}
      </FieldSet>
    </div>
  )
}

function TextFields({
  id,
  font,
  sizePt,
  align,
  readOnly,
  onChange,
}: {
  id: string
  font: Font
  sizePt: number
  align: Align
  readOnly: boolean
  onChange: (kind: { font: Font; sizePt: number; align: Align }) => void
}) {
  const t = useT()
  return (
    <FieldSet>
      <FieldLegend variant="label">{t("canvas.text")}</FieldLegend>
      <div className="grid grid-cols-2 gap-3">
        <Field>
          <FieldLabel htmlFor={`${id}-font`}>{t("canvas.font")}</FieldLabel>
          <Select
            value={font}
            onValueChange={(value) => {
              if (value === "geistMonoBold" || value === "geistBold") {
                onChange({ font: value, sizePt, align })
              }
            }}
            items={FONTS}
            disabled={readOnly}
          >
            <SelectTrigger id={`${id}-font`} className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectGroup>
                {FONTS.map((f) => (
                  <SelectItem key={f.value} value={f.value}>
                    {f.label}
                  </SelectItem>
                ))}
              </SelectGroup>
            </SelectContent>
          </Select>
        </Field>
        <NumberField
          id={`${id}-size-pt`}
          label={t("canvas.size")}
          unit="pt"
          digits={2}
          value={sizePt}
          disabled={readOnly}
          onChange={(next) => onChange({ font, sizePt: next, align })}
        />
      </div>
      <Field>
        <FieldLabel id={`${id}-align`}>{t("canvas.alignment")}</FieldLabel>
        <ToggleGroup
          aria-labelledby={`${id}-align`}
          variant="outline"
          size="sm"
          disabled={readOnly}
          value={[align]}
          onValueChange={(next: Array<unknown>) => {
            const value = next[0]
            if (value === "left" || value === "center" || value === "right") {
              onChange({ font, sizePt, align: value })
            }
          }}
        >
          <ToggleGroupItem value="left" aria-label={t("canvas.alignLeft")}>
            <IconAlignLeft />
          </ToggleGroupItem>
          <ToggleGroupItem value="center" aria-label={t("canvas.alignCenter")}>
            <IconAlignCenter />
          </ToggleGroupItem>
          <ToggleGroupItem value="right" aria-label={t("canvas.alignRight")}>
            <IconAlignRight />
          </ToggleGroupItem>
        </ToggleGroup>
      </Field>
    </FieldSet>
  )
}
