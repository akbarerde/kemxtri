import { useState } from "react"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
  InputGroupText,
} from "@workspace/ui/components/input-group"

/** Up to `digits` decimals, without trailing zeros. */
const format = (value: number, digits: number) =>
  String(Number(value.toFixed(digits)))

interface NumberFieldProps {
  id: string
  label: string
  value: number
  unit: string
  onChange: (value: number) => void
  /** Decimals shown (the stored value keeps its precision). */
  digits?: number
  disabled?: boolean
}

/**
 * A number with its unit. Each valid entry applies at once; leaving the
 * field shows the stored value again.
 */
export function NumberField({
  id,
  label,
  value,
  unit,
  onChange,
  digits = 3,
  disabled,
}: NumberFieldProps) {
  const [text, setText] = useState<string | null>(null)
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <InputGroup>
        <InputGroupInput
          id={id}
          inputMode="decimal"
          autoComplete="off"
          className="tabular-nums"
          disabled={disabled}
          value={text ?? format(value, digits)}
          onChange={(event) => {
            const raw = event.target.value
            setText(raw)
            const parsed = Number(raw.replace(",", "."))
            if (raw.trim() !== "" && Number.isFinite(parsed)) onChange(parsed)
          }}
          onBlur={() => setText(null)}
          onKeyDown={(event) => {
            if (event.key === "Enter") setText(null)
          }}
        />
        <InputGroupAddon align="inline-end">
          <InputGroupText>{unit}</InputGroupText>
        </InputGroupAddon>
      </InputGroup>
    </Field>
  )
}
