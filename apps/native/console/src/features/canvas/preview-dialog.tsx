import { useState } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle } from "@tabler/icons-react"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { PreflightList } from "./preflight-list"
import { recordPreviewQuery, sheetPreviewQuery } from "./queries"
import { BAND_HEIGHT_MM, BAND_WIDTH_MM } from "./element"
import type { CanvasElement } from "./element"
import { OutputViewer } from "./output-viewer"
import { RowNavigator } from "./row-navigator"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"
import { translateMessage } from "@/lib/i18n/error-match"

const ROWS_PER_SHEET = 30
/** The print sheet (mm). */
const SHEET_WIDTH_MM = 455
const SHEET_HEIGHT_MM = 315

interface PreviewDialogProps {
  wristbandId: string
  name: string
  elements: ReadonlyArray<CanvasElement>
  total: number
  rowNo: number
  onRowChange: (rowNo: number) => void
  open: boolean
  onOpenChange: (open: boolean) => void
}

/** Print previews of the current canvas, with checks over all rows. */
export function PreviewDialog({
  wristbandId,
  name,
  elements,
  total,
  rowNo,
  onRowChange,
  open,
  onOpenChange,
}: PreviewDialogProps) {
  const [view, setView] = useState<"sheets" | "rows">("sheets")
  const [sheetNo, setSheetNo] = useState(1)
  const t = useT()
  const sheets = Math.max(1, Math.ceil(total / ROWS_PER_SHEET))
  const sheet = Math.min(sheetNo, sheets)
  const switcher = (
    <ToggleGroup
      aria-label={t("canvas.preview")}
      variant="outline"
      size="sm"
      value={[view]}
      onValueChange={(next: Array<unknown>) => {
        const value = next[0]
        if (value === "sheets" || value === "rows") setView(value)
      }}
    >
      <ToggleGroupItem value="sheets">{t("canvas.sheets")}</ToggleGroupItem>
      <ToggleGroupItem value="rows">{t("canvas.rows")}</ToggleGroupItem>
    </ToggleGroup>
  )
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex h-[92vh] flex-col sm:max-w-[min(96vw,110rem)]">
        <DialogHeader>
          <DialogTitle>{t("canvas.preview")}</DialogTitle>
          <DialogDescription>
            {view === "sheets"
              ? t("canvas.previewSheet", { name, sheet, sheets })
              : t("canvas.previewRow", { name, row: rowNo })}
          </DialogDescription>
        </DialogHeader>
        <div className="grid min-h-0 flex-1 gap-4 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_20rem] lg:overflow-visible">
          {view === "sheets" ? (
            <SheetView
              wristbandId={wristbandId}
              sheetNo={sheet}
              sheets={sheets}
              onSheetChange={setSheetNo}
              elements={elements}
              switcher={switcher}
            />
          ) : (
            <RowView
              wristbandId={wristbandId}
              rowNo={rowNo}
              total={total}
              onRowChange={onRowChange}
              elements={elements}
              switcher={switcher}
            />
          )}
          <section className="flex min-h-0 flex-col gap-3 lg:overflow-y-auto">
            <h3 className="font-heading font-medium">
              {t("canvas.checksTitle")}
            </h3>
            <PreflightList
              wristbandId={wristbandId}
              elements={elements}
              total={total}
            />
          </section>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** Whole sheets (455 × 315 mm) as they print. */
function SheetView({
  wristbandId,
  sheetNo,
  sheets,
  onSheetChange,
  elements,
  switcher,
}: {
  wristbandId: string
  sheetNo: number
  sheets: number
  onSheetChange: (sheetNo: number) => void
  elements: ReadonlyArray<CanvasElement>
  switcher: ReactNode
}) {
  const [widthPx, setWidthPx] = useState(1600)
  const t = useT()
  const preview = useQuery(
    sheetPreviewQuery(wristbandId, sheetNo, widthPx, elements)
  )
  return (
    <OutputViewer
      widthMm={SHEET_WIDTH_MM}
      heightMm={SHEET_HEIGHT_MM}
      png={preview.data?.image.pngBase64 ?? null}
      pngWidthPx={preview.data?.image.widthPx ?? null}
      fetching={preview.isFetching}
      error={preview.isError ? commandErrorMessage(preview.error) : null}
      alt={t("canvas.sheetAlt", { n: sheetNo })}
      onRenderWidth={setWidthPx}
      onPrevious={sheetNo > 1 ? () => onSheetChange(sheetNo - 1) : undefined}
      onNext={sheetNo < sheets ? () => onSheetChange(sheetNo + 1) : undefined}
      toolbar={
        <>
          {switcher}
          <RowNavigator
            noun="Sheet"
            rowNo={sheetNo}
            total={sheets}
            onChange={onSheetChange}
          />
        </>
      }
    />
  )
}

/** One row's wristband as it prints, with what can't be drawn. */
function RowView({
  wristbandId,
  rowNo,
  total,
  onRowChange,
  elements,
  switcher,
}: {
  wristbandId: string
  rowNo: number
  total: number
  onRowChange: (rowNo: number) => void
  elements: ReadonlyArray<CanvasElement>
  switcher: ReactNode
}) {
  const [widthPx, setWidthPx] = useState(1600)
  const t = useT()
  const preview = useQuery(
    recordPreviewQuery(wristbandId, rowNo, widthPx, elements)
  )
  return (
    <div className="flex min-h-0 flex-col gap-2">
      <OutputViewer
        widthMm={BAND_WIDTH_MM}
        heightMm={BAND_HEIGHT_MM}
        png={preview.data?.image.pngBase64 ?? null}
        pngWidthPx={preview.data?.image.widthPx ?? null}
        fetching={preview.isFetching}
        error={preview.isError ? commandErrorMessage(preview.error) : null}
        alt={t("canvas.rowAlt", { n: rowNo })}
        onRenderWidth={setWidthPx}
        onPrevious={rowNo > 1 ? () => onRowChange(rowNo - 1) : undefined}
        onNext={rowNo < total ? () => onRowChange(rowNo + 1) : undefined}
        toolbar={
          <>
            {switcher}
            <RowNavigator rowNo={rowNo} total={total} onChange={onRowChange} />
          </>
        }
      />
      {!preview.isPlaceholderData &&
        preview.data?.problems.map((problem) => (
          <p
            key={problem}
            className="flex items-center gap-1.5 text-sm text-destructive"
            data-slot="row-problem"
          >
            <IconAlertTriangle className="size-4 shrink-0" />
            {translateMessage(problem, t)}
          </p>
        ))}
    </div>
  )
}
