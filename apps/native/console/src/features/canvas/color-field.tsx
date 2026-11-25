import { useState } from "react"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { K100, WHITE, cmykToCss, sameColor } from "./element"
import type { Color } from "./element"
import { NumberField } from "./number-field"
import { useT } from "@/lib/i18n"

type Choice = "k100" | "white" | "custom"

const choiceOf = (color: Color): Choice =>
  sameColor(color, K100) ? "k100" : sameColor(color, WHITE) ? "white" : "custom"

interface ColorFieldProps {
  id: string
  color: Color
  onChange: (color: Color) => void
  disabled?: boolean
}

/** K100 (the default), White, or custom C/M/Y/K percentages. */
export function ColorField({ id, color, onChange, disabled }: ColorFieldProps) {
  const [custom, setCustom] = useState(choiceOf(color) === "custom")
  const choice: Choice = custom ? "custom" : choiceOf(color)
  const t = useT()
  return (
    <div className="flex flex-col gap-3">
      <Field>
        <FieldLabel id={`${id}-label`}>{t("canvas.color")}</FieldLabel>
        <div className="flex items-center gap-2">
          <span
            aria-hidden
            className="size-6 shrink-0 rounded-sm ring-1 ring-foreground/20"
            style={{ background: cmykToCss(color) }}
          />
          <ToggleGroup
            aria-labelledby={`${id}-label`}
            variant="outline"
            size="sm"
            disabled={disabled}
            value={[choice]}
            onValueChange={(next: Array<unknown>) => {
              const value = next[0]
              if (value === "k100" || value === "white") {
                setCustom(false)
                onChange(value === "k100" ? K100 : WHITE)
              } else if (value === "custom") {
                setCustom(true)
              }
            }}
          >
            <ToggleGroupItem value="k100">K100</ToggleGroupItem>
            <ToggleGroupItem value="white">{t("canvas.white")}</ToggleGroupItem>
            <ToggleGroupItem value="custom">
              {t("canvas.custom")}
            </ToggleGroupItem>
          </ToggleGroup>
        </div>
      </Field>
      {choice === "custom" && (
        <div className="grid grid-cols-4 gap-2">
          {(["c", "m", "y", "k"] as const).map((channel) => (
            <NumberField
              key={channel}
              id={`${id}-${channel}`}
              label={channel.toUpperCase()}
              unit="%"
              digits={1}
              disabled={disabled}
              value={color[channel]}
              onChange={(value) => onChange({ ...color, [channel]: value })}
            />
          ))}
        </div>
      )}
    </div>
  )
}
