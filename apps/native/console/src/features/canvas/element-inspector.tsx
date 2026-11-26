import { IconAlertTriangle, IconRotate } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import { Switch } from "@workspace/ui/components/switch"
import { Separator } from "@workspace/ui/components/separator"

import { ColorField } from "./color-field"
import {
  LIMITS,
  clampElement,
  defaultPanelFor,
  hasPaddedPanel,
  paddedPanel,
  panelBaseOffset,
  rotateQuarter,
  tidy,
} from "./element"
import type { CanvasElement } from "./element"
import { NumberField } from "./number-field"
import { useT } from "@/lib/i18n"

const clampPanelSize = (value: number, [min, max]: readonly [number, number]) =>
  tidy(Math.min(max, Math.max(min, value)))

interface ElementInspectorProps {
  element: CanvasElement
  /** What is wrong with the current row's value, if anything. */
  problem: string | null
  onChange: (element: CanvasElement) => void
  readOnly: boolean
  /** The box follows the text: width and height are not typed. */
  fitted?: boolean
}

/** The selected element's box, rotation, color and panel. */
export function ElementInspector({
  element: el,
  problem,
  onChange,
  readOnly,
  fitted = false,
}: ElementInspectorProps) {
  const id = `el-${el.id}`
  const t = useT()
  const qr = el.kind.kind === "qr"
  const panel = el.panel
  const panelBase = panel
    ? panelBaseOffset(el, panel.widthMm, panel.heightMm)
    : null
  const panelOffsetX =
    panel && panelBase ? tidy(panel.offsetXMm - panelBase.x) : 0
  const panelOffsetY =
    panel && panelBase ? tidy(panel.offsetYMm - panelBase.y) : 0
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
            offsetXMm: tidy(next.panel.offsetXMm * scale),
            offsetYMm: tidy(next.panel.offsetYMm * scale),
            widthMm: tidy(next.panel.widthMm * scale),
            heightMm: tidy(next.panel.heightMm * scale),
          },
        })
      )
      return
    }
    if (
      el.panel &&
      (next.widthMm !== el.widthMm || next.heightMm !== el.heightMm)
    ) {
      if (hasPaddedPanel(el)) {
        next.panel = paddedPanel(
          next.widthMm,
          next.heightMm,
          next.panel ?? el.panel
        )
      } else if (panelBase) {
        const nextPanel = next.panel ?? el.panel
        const nextBase = panelBaseOffset(
          next,
          nextPanel.widthMm,
          nextPanel.heightMm
        )
        next.panel = {
          ...nextPanel,
          offsetXMm: tidy(nextBase.x + panelOffsetX),
          offsetYMm: tidy(nextBase.y + panelOffsetY),
        }
      }
    }
    onChange(next)
  }

  return (
    <div className="flex flex-col gap-3">
      {problem && (
        <p
          className="flex items-center gap-1.5 text-sm text-destructive"
          role="status"
        >
          <IconAlertTriangle className="size-4 shrink-0" />
          {problem}
        </p>
      )}

      <FieldSet className="gap-3">
        <FieldLegend variant="label">{t("canvas.position")}</FieldLegend>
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
        </div>
      </FieldSet>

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
        <FieldSet className="gap-3">
          <FieldLegend variant="label">{t("canvas.size")}</FieldLegend>
          <div className="grid grid-cols-2 gap-2">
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
          </div>
          {fitted && (
            <p className="text-xs text-muted-foreground">
              {t("canvas.fitsText")}
            </p>
          )}
        </FieldSet>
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

      <Separator />
      <ColorField
        id={`${id}-color`}
        label={t("canvas.objectColor")}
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
                    ? defaultPanelFor(el)
                    : null,
              })
            }
          />
        </Field>
        {panel && !panel.hidden && (
          <>
            <ColorField
              id={`${id}-background-color`}
              label={t("canvas.color")}
              color={panel.color}
              disabled={readOnly}
              onChange={(color) => set({ panel: { ...panel, color } })}
            />
            <div className="grid grid-cols-2 gap-2">
              <NumberField
                id={`${id}-panel-x`}
                label={t("canvas.offsetX")}
                unit="mm"
                value={panelOffsetX}
                disabled={readOnly}
                onChange={(offsetXMm) =>
                  set({
                    panel: {
                      ...panel,
                      offsetXMm: tidy((panelBase?.x ?? 0) + offsetXMm),
                    },
                  })
                }
              />
              <NumberField
                id={`${id}-panel-y`}
                label={t("canvas.offsetY")}
                unit="mm"
                value={panelOffsetY}
                disabled={readOnly}
                onChange={(offsetYMm) =>
                  set({
                    panel: {
                      ...panel,
                      offsetYMm: tidy((panelBase?.y ?? 0) + offsetYMm),
                    },
                  })
                }
              />
              <NumberField
                id={`${id}-panel-w`}
                label={t("canvas.width")}
                unit="mm"
                value={panel.widthMm}
                disabled={readOnly}
                onChange={(widthMm) => {
                  const nextWidth = clampPanelSize(widthMm, LIMITS.panelWidth)
                  const nextBase = panelBaseOffset(
                    el,
                    nextWidth,
                    panel.heightMm
                  )
                  set({
                    panel: {
                      ...panel,
                      widthMm: nextWidth,
                      offsetXMm: tidy(nextBase.x + panelOffsetX),
                    },
                  })
                }}
              />
              <NumberField
                id={`${id}-panel-h`}
                label={t("canvas.height")}
                unit="mm"
                value={panel.heightMm}
                disabled={readOnly}
                onChange={(heightMm) => {
                  const nextHeight = clampPanelSize(
                    heightMm,
                    LIMITS.panelHeight
                  )
                  const nextBase = panelBaseOffset(
                    el,
                    panel.widthMm,
                    nextHeight
                  )
                  set({
                    panel: {
                      ...panel,
                      heightMm: nextHeight,
                      offsetYMm: tidy(nextBase.y + panelOffsetY),
                    },
                  })
                }}
              />
            </div>
          </>
        )}
      </FieldSet>
    </div>
  )
}
