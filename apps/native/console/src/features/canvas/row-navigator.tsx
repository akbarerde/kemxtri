import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { ButtonGroup } from "@workspace/ui/components/button-group"

import { formatCount } from "@/lib/format"

/** ◀ Row n / total ▶ (or Sheet). */
export function RowNavigator({
  rowNo,
  total,
  onChange,
  noun = "Row",
}: {
  rowNo: number
  total: number
  onChange: (rowNo: number) => void
  noun?: "Row" | "Sheet"
}) {
  const lower = noun.toLowerCase()
  return (
    <ButtonGroup aria-label={noun}>
      <Button
        variant="outline"
        size="icon"
        aria-label={`Previous ${lower}`}
        disabled={rowNo <= 1}
        onClick={() => onChange(rowNo - 1)}
      >
        <IconChevronLeft />
      </Button>
      <span
        className="flex h-8 items-center border-y px-3 text-sm tabular-nums"
        data-slot={`${lower}-position`}
      >
        {noun} {formatCount(rowNo)} / {formatCount(total)}
      </span>
      <Button
        variant="outline"
        size="icon"
        aria-label={`Next ${lower}`}
        disabled={rowNo >= total}
        onClick={() => onChange(rowNo + 1)}
      >
        <IconChevronRight />
      </Button>
    </ButtonGroup>
  )
}
