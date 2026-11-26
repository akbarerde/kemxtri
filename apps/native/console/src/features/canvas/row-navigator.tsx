import { useState } from "react"
import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { ButtonGroup } from "@workspace/ui/components/button-group"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"

/** ◀ Row n / total ▶ (or Sheet). */
export function RowNavigator({
  rowNo,
  total,
  onChange,
  noun = "Row",
  className,
}: {
  rowNo: number
  total: number
  onChange: (rowNo: number) => void
  noun?: "Row" | "Sheet"
  className?: string
}) {
  const t = useT()
  const lower = noun.toLowerCase()
  const sheet = noun === "Sheet"
  const label = t(sheet ? "canvas.sheet" : "canvas.row")
  const [draft, setDraft] = useState<string | null>(null)
  const apply = () => {
    setDraft(null)
    if (draft === null || draft === "") return
    const next = Math.max(1, Math.min(total, Number(draft)))
    if (next !== rowNo) onChange(next)
  }
  return (
    <ButtonGroup
      aria-label={label}
      className={cn("rounded-lg inset-ring inset-ring-border", className)}
    >
      <Button
        variant="ghost"
        size="icon-sm"
        className="shrink-0"
        aria-label={t(sheet ? "canvas.previousSheet" : "canvas.previousRow")}
        disabled={rowNo <= 1}
        onClick={() => onChange(rowNo - 1)}
      >
        <IconChevronLeft />
      </Button>
      <span
        className="flex h-7 flex-1 items-center justify-center gap-1 px-1 text-sm whitespace-nowrap tabular-nums"
        data-slot={`${lower}-position`}
      >
        <span>{label}</span>
        <input
          aria-label={t(sheet ? "canvas.goToSheet" : "canvas.goToRow")}
          className="field-sizing-content min-w-[1ch] rounded-sm bg-transparent text-center outline-none focus-visible:ring-1 focus-visible:ring-ring"
          inputMode="numeric"
          autoComplete="off"
          maxLength={String(total).length + 1}
          value={draft ?? String(rowNo)}
          disabled={total <= 1}
          onFocus={(event) => event.currentTarget.select()}
          onChange={(event) => {
            const value = event.currentTarget.value
            if (/^\d*$/.test(value)) setDraft(value)
          }}
          onBlur={apply}
          onKeyDown={(event) => {
            event.stopPropagation()
            if (event.key === "Enter") {
              event.preventDefault()
              event.currentTarget.blur()
            } else if (event.key === "Escape") {
              event.preventDefault()
              setDraft(null)
            }
          }}
        />
        <span>/ {t.count(total)}</span>
      </span>
      <Button
        variant="ghost"
        size="icon-sm"
        className="shrink-0"
        aria-label={t(sheet ? "canvas.nextSheet" : "canvas.nextRow")}
        disabled={rowNo >= total}
        onClick={() => onChange(rowNo + 1)}
      >
        <IconChevronRight />
      </Button>
    </ButtonGroup>
  )
}
