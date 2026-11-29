import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"

export function SalesSelect<TValue extends string>({
  value,
  items,
  onChange,
  label,
  id,
  disabled,
  className,
}: {
  value: TValue
  items: ReadonlyArray<{ value: TValue; label: string }>
  onChange: (value: TValue) => void
  label: string
  id?: string
  disabled?: boolean
  className?: string
}) {
  return (
    <Select
      value={value}
      items={items}
      disabled={disabled}
      onValueChange={(next) => next !== null && onChange(next)}
    >
      <SelectTrigger id={id} aria-label={label} className={className}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectGroup>
          {items.map((item) => (
            <SelectItem key={item.value} value={item.value}>
              {item.label}
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  )
}
