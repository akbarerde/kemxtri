import { Button } from "@workspace/ui/components/button"
import { Input } from "@workspace/ui/components/input"

import { suggestCategories } from "./suggest-categories"

interface SuggestionFieldProps {
  id: string
  name: string
  value: string
  invalid: boolean
  /** Values already in use, most relevant first. */
  options: ReadonlyArray<string>
  /** For screen readers, for example "Suggested categories". */
  suggestionsLabel: string
  placeholder: string
  onChange: (value: string) => void
  onBlur: () => void
}

/**
 * Free-text input with chips for values already in use, so "VVIP" or
 * "Tyvek" is not typed three different ways. Chips stand in for a combobox
 * popup on purpose: every option stays visible at once.
 */
export function SuggestionField({
  id,
  name,
  value,
  invalid,
  options,
  suggestionsLabel,
  placeholder,
  onChange,
  onBlur,
}: SuggestionFieldProps) {
  const suggestions = suggestCategories(options, value)

  return (
    <div className="flex flex-col gap-2">
      <Input
        id={id}
        name={name}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onBlur={onBlur}
        aria-invalid={invalid}
        autoComplete="off"
        placeholder={placeholder}
      />
      {suggestions.length > 0 && (
        <div
          className="flex flex-wrap gap-1.5"
          role="group"
          aria-label={suggestionsLabel}
        >
          {suggestions.map((option) => (
            <Button
              key={option}
              type="button"
              variant="outline"
              size="xs"
              onClick={() => onChange(option)}
            >
              {option}
            </Button>
          ))}
        </div>
      )}
    </div>
  )
}
