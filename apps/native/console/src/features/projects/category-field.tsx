import { useQuery } from "@tanstack/react-query"
import { Button } from "@workspace/ui/components/button"
import { Input } from "@workspace/ui/components/input"

import { categoriesQuery } from "./queries"
import { suggestCategories } from "./suggest-categories"

interface CategoryFieldProps {
  id: string
  name: string
  value: string
  invalid: boolean
  onChange: (value: string) => void
  onBlur: () => void
}

/**
 * Free-text category input with chips for categories already in use, so
 * "VVIP" is not typed three different ways. Chips stand in for a combobox
 * popup on purpose: every option stays visible at once.
 */
export function CategoryField({
  id,
  name,
  value,
  invalid,
  onChange,
  onBlur,
}: CategoryFieldProps) {
  const { data: categories = [] } = useQuery(categoriesQuery)
  const suggestions = suggestCategories(categories, value)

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
        placeholder="For example VVIP, Crew, GA"
      />
      {suggestions.length > 0 && (
        <div
          className="flex flex-wrap gap-1.5"
          role="group"
          aria-label="Suggested categories"
        >
          {suggestions.map((category) => (
            <Button
              key={category}
              type="button"
              variant="outline"
              size="xs"
              onClick={() => onChange(category)}
            >
              {category}
            </Button>
          ))}
        </div>
      )}
    </div>
  )
}
