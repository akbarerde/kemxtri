import { useId, useState } from "react"
import {
  Field,
  FieldDescription,
  FieldLabel,
} from "@workspace/ui/components/field"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
  InputGroupText,
} from "@workspace/ui/components/input-group"
import { useT } from "@/lib/i18n"

/** The typed number, or NaN while the text is empty or incomplete. */
const parse = (raw: string) =>
  raw.trim() === "" ? Number.NaN : Number(raw.replace(",", "."))

interface NumberFieldProps {
  id: string
  label: string
  value: number
  unit: string
  onChange: (value: number) => void
  /** Decimals shown (the stored value keeps its precision). */
  digits?: number
  disabled?: boolean
  compact?: boolean
}

/**
 * A number with its unit. Each valid entry applies at once; leaving the
 * field shows the stored value again. While typing, a number the layout
 * keeps within its limits (or turns into another angle) says what it
 * became.
 */
export function NumberField({
  id,
  label,
  value,
  unit,
  onChange,
  digits = 3,
  disabled,
  compact = false,
}: NumberFieldProps) {
  const [text, setText] = useState<string | null>(null)
  const noteId = useId()
  const t = useT()
  // Up to `digits` decimals, without trailing zeros, in the UI language.
  const show = (n: number) =>
    t.number(n, { maximumFractionDigits: digits, useGrouping: false })
  const typed = text === null ? Number.NaN : parse(text)
  const applied =
    Number.isFinite(typed) && Math.abs(typed - value) > 1e-9
      ? `${show(value)}${unit === "°" ? "" : " "}${unit}`
      : null
  return (
    <Field className="min-w-0">
      <FieldLabel htmlFor={id} className={compact ? "sr-only" : undefined}>
        {label}
      </FieldLabel>
      <InputGroup className={compact ? "h-7 text-xs" : undefined}>
        <InputGroupInput
          id={id}
          inputMode="decimal"
          autoComplete="off"
          className={compact ? "px-2 text-xs tabular-nums" : "tabular-nums"}
          disabled={disabled}
          aria-describedby={applied ? noteId : undefined}
          value={text ?? show(value)}
          onChange={(event) => {
            const raw = event.target.value
            setText(raw)
            const parsed = parse(raw)
            if (Number.isFinite(parsed)) onChange(parsed)
          }}
          onBlur={() => setText(null)}
          onKeyDown={(event) => {
            if (event.key === "Enter") setText(null)
          }}
        />
        <InputGroupAddon align="inline-end">
          <InputGroupText className={compact ? "text-xs" : undefined}>
            {unit}
          </InputGroupText>
        </InputGroupAddon>
      </InputGroup>
      {applied && (
        <FieldDescription
          id={noteId}
          aria-live="polite"
          className={compact ? "sr-only" : undefined}
        >
          {t("canvas.appliedAs", { value: applied })}
        </FieldDescription>
      )}
    </Field>
  )
}
