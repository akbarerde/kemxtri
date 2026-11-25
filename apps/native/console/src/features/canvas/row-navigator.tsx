import { IconChevronLeft, IconChevronRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { ButtonGroup } from "@workspace/ui/components/button-group"

import { useT } from "@/lib/i18n"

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
  const t = useT()
  const lower = noun.toLowerCase()
  const sheet = noun === "Sheet"
  return (
    <ButtonGroup aria-label={t(sheet ? "canvas.sheet" : "canvas.row")}>
      <Button
        variant="outline"
        size="icon"
        aria-label={t(sheet ? "canvas.previousSheet" : "canvas.previousRow")}
        disabled={rowNo <= 1}
        onClick={() => onChange(rowNo - 1)}
      >
        <IconChevronLeft />
      </Button>
      <span
        className="flex h-8 items-center border-y px-3 text-sm tabular-nums"
        data-slot={`${lower}-position`}
      >
        {t(sheet ? "canvas.sheet" : "canvas.row")} {t.count(rowNo)} /{" "}
        {t.count(total)}
      </span>
      <Button
        variant="outline"
        size="icon"
        aria-label={t(sheet ? "canvas.nextSheet" : "canvas.nextRow")}
        disabled={rowNo >= total}
        onClick={() => onChange(rowNo + 1)}
      >
        <IconChevronRight />
      </Button>
    </ButtonGroup>
  )
}
