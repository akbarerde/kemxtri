import { useEffect, useRef, useState } from "react"
import { IconColorPicker } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { toast } from "sonner"

import { K100, WHITE, cmykToCss, rgbToCmyk, sameColor } from "./element"
import type { Color } from "./element"
import { sampleCanvasColor } from "./eyedropper"
import { useT } from "@/lib/i18n"

const PRESETS = [
  ["canvas.black", K100],
  ["canvas.darkGray", rgbToCmyk(75, 85, 99)],
  ["canvas.gray", rgbToCmyk(148, 163, 184)],
  ["canvas.lightGray", rgbToCmyk(226, 232, 240)],
  ["canvas.white", WHITE],
  ["canvas.brown", rgbToCmyk(146, 64, 14)],
  ["canvas.maroon", rgbToCmyk(153, 27, 27)],
  ["canvas.red", rgbToCmyk(214, 44, 54)],
  ["canvas.orange", rgbToCmyk(242, 140, 40)],
  ["canvas.amber", rgbToCmyk(245, 158, 11)],
  ["canvas.yellow", rgbToCmyk(234, 179, 8)],
  ["canvas.lime", rgbToCmyk(132, 204, 22)],
  ["canvas.green", rgbToCmyk(35, 134, 79)],
  ["canvas.teal", rgbToCmyk(13, 148, 136)],
  ["canvas.cyan", rgbToCmyk(6, 182, 212)],
  ["canvas.sky", rgbToCmyk(56, 189, 248)],
  ["canvas.blue", rgbToCmyk(48, 99, 208)],
  ["canvas.navy", rgbToCmyk(30, 58, 138)],
  ["canvas.indigo", rgbToCmyk(99, 102, 241)],
  ["canvas.purple", rgbToCmyk(134, 71, 187)],
  ["canvas.pink", rgbToCmyk(236, 72, 153)],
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
        <FieldLabel id={`${id}-label`}>{label}</FieldLabel>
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
            onClick={() => onChange(preset)}
          >
            <span
              aria-hidden
              className="size-4 rounded-sm ring-1 ring-foreground/25"
              style={{ background: cmykToCss(preset) }}
            />
          </Button>
        ))}
      </div>
    </Field>
  )
}
