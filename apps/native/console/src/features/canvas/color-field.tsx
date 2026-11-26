import { useEffect, useRef, useState } from "react"
import { IconColorPicker } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { toast } from "sonner"

import { K100, WHITE, cmykToCss, rgbToCmyk, sameColor } from "./element"
import type { Color } from "./element"
import { sampleCanvasColor } from "./eyedropper"
import { NumberField } from "./number-field"
import { useT } from "@/lib/i18n"

const PRESETS = [
  ["canvas.black", K100],
  ["canvas.white", WHITE],
  ["canvas.red", rgbToCmyk(214, 44, 54)],
  ["canvas.orange", rgbToCmyk(242, 140, 40)],
  ["canvas.green", rgbToCmyk(35, 134, 79)],
  ["canvas.blue", rgbToCmyk(48, 99, 208)],
  ["canvas.purple", rgbToCmyk(134, 71, 187)],
] as const

interface ColorFieldProps {
  id: string
  label: string
  color: Color
  onChange: (color: Color) => void
  disabled?: boolean
}

export function ColorField({
  id,
  label,
  color,
  onChange,
  disabled,
}: ColorFieldProps) {
  const t = useT()
  const [custom, setCustom] = useState<boolean | null>(null)
  const showCustom =
    custom ?? !PRESETS.some(([, preset]) => sameColor(color, preset))
  const [picking, setPicking] = useState(false)
  const sampling = useRef<AbortController | null>(null)
  const applyColor = useRef(onChange)
  const pickLabel = t("canvas.eyedropper")

  useEffect(() => () => sampling.current?.abort(), [disabled])
  useEffect(() => {
    applyColor.current = onChange
  }, [onChange])

  async function pickColor(trigger: HTMLButtonElement) {
    if (sampling.current) return
    const sample = new AbortController()
    sampling.current = sample
    setPicking(true)
    try {
      const sampledColor = await sampleCanvasColor(trigger, sample.signal)
      if (!sampledColor || sample.signal.aborted) return
      setCustom(null)
      applyColor.current(sampledColor)
    } catch {
      if (!sample.signal.aborted) toast.error(t("canvas.eyedropperFailed"))
    } finally {
      sampling.current = null
      setPicking(false)
    }
  }

  return (
    <Field role="group" aria-labelledby={`${id}-label`}>
      <div className="flex flex-wrap items-center justify-between gap-x-2 gap-y-1">
        <FieldLabel id={`${id}-label`}>
          <span
            aria-hidden
            className="size-3.5 shrink-0 rounded-sm ring-1 ring-foreground/25"
            style={{ background: cmykToCss(color) }}
          />
          {label}
        </FieldLabel>
        <div className="flex items-center gap-1">
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-expanded={showCustom}
            aria-controls={`${id}-cmyk`}
            disabled={disabled}
            onClick={() => setCustom(!showCustom)}
          >
            {t("canvas.custom")}
          </Button>
          <Button
            type="button"
            variant={picking ? "secondary" : "outline"}
            size="icon-sm"
            aria-label={pickLabel}
            aria-pressed={picking}
            title={pickLabel}
            disabled={disabled}
            onClick={(event) => void pickColor(event.currentTarget)}
          >
            <IconColorPicker aria-hidden />
          </Button>
        </div>
      </div>
      {picking && (
        <p role="status" className="text-xs text-muted-foreground">
          {t("canvas.eyedropperHint")}
        </p>
      )}
      <div className="flex flex-wrap gap-1">
        {PRESETS.map(([name, preset]) => (
          <Button
            key={name}
            type="button"
            variant="ghost"
            size="icon-xs"
            className="shrink-0 aria-pressed:ring-1 aria-pressed:ring-foreground"
            aria-pressed={sameColor(color, preset)}
            aria-label={t(name)}
            title={t(name)}
            disabled={disabled}
            onClick={() => {
              setCustom(false)
              onChange(preset)
            }}
          >
            <span
              aria-hidden
              className="size-4 rounded-sm ring-1 ring-foreground/25"
              style={{ background: cmykToCss(preset) }}
            />
          </Button>
        ))}
      </div>
      <div id={`${id}-cmyk`} hidden={!showCustom}>
        {showCustom && (
          <div className="grid grid-cols-2 gap-2 @min-[17rem]/inspector:grid-cols-4">
            {(["c", "m", "y", "k"] as const).map((channel) => (
              <NumberField
                key={channel}
                id={`${id}-${channel}`}
                label={channel.toUpperCase()}
                unit="%"
                digits={1}
                disabled={disabled}
                value={color[channel]}
                onChange={(value) => {
                  setCustom(true)
                  onChange({ ...color, [channel]: value })
                }}
              />
            ))}
          </div>
        )}
      </div>
    </Field>
  )
}
