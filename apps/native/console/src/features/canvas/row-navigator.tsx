import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { ButtonGroup } from "@workspace/ui/components/button-group"

import { formatCount } from "@/lib/format"

/** ◀ row n of total ▶ */
export function RowNavigator({
  rowNo,
  total,
  onChange,
}: {
  rowNo: number
  total: number
  onChange: (rowNo: number) => void
}) {
  return (
    <ButtonGroup aria-label="Row">
      <Button
        variant="outline"
        size="icon"
        aria-label="Previous row"
        disabled={rowNo <= 1}
        onClick={() => onChange(rowNo - 1)}
      >
        <IconChevronLeft />
      </Button>
      <span
        className="flex h-8 items-center border-y px-3 text-sm tabular-nums"
        data-slot="row-position"
      >
        Row {formatCount(rowNo)} / {formatCount(total)}
      </span>
      <Button
        variant="outline"
        size="icon"
        aria-label="Next row"
        disabled={rowNo >= total}
        onClick={() => onChange(rowNo + 1)}
      >
        <IconChevronRight />
      </Button>
    </ButtonGroup>
  )
}
