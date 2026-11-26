import { useState } from "react"
import type { ReactNode } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle, IconPrinter } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { PreflightList } from "./preflight-list"
import { preflightQuery, recordPreviewQuery } from "./queries"
import { BAND_HEIGHT_MM, BAND_WIDTH_MM } from "./element"
import type { CanvasElement } from "./element"
import { OutputViewer } from "./output-viewer"
import { RowNavigator } from "./row-navigator"
import { GenerateDialog } from "@/features/generate/generate-dialog"
import { sheetPreviewQuery } from "@/features/generate/queries"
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
  /** The saved layout. */
  elements: ReadonlyArray<CanvasElement>
  savedAtMs: number
  total: number
  rowNo: number
  onRowChange: (rowNo: number) => void
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * The output exactly as it prints (rendered by the engine from the saved
 * canvas): whole sheets, or one row's wristband; the problems the canvas
 * has with any row; and Generate.
 */
export function PreviewDialog({
  wristbandId,
  name,
  elements,
  savedAtMs,
  total,
  rowNo,
  onRowChange,
  open,
  onOpenChange,
}: PreviewDialogProps) {
  const [view, setView] = useState<"sheets" | "rows">("sheets")
  const [sheetNo, setSheetNo] = useState(1)
  const [generating, setGenerating] = useState(false)
  const t = useT()
  const sheets = Math.max(1, Math.ceil(total / ROWS_PER_SHEET))
  const sheet = Math.min(sheetNo, sheets)
  const check = useQuery({
    ...preflightQuery(wristbandId, savedAtMs),
    enabled: open,
  })
  const blocked = !check.isSuccess || check.data.length > 0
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
              savedAtMs={savedAtMs}
              switcher={switcher}
            />
          ) : (
            <RowView
              wristbandId={wristbandId}
              rowNo={rowNo}
              total={total}
              onRowChange={onRowChange}
              savedAtMs={savedAtMs}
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
              savedAtMs={savedAtMs}
            />
          </section>
        </div>
        <DialogFooter className="items-center">
          {check.isSuccess && check.data.length > 0 && (
            <p className="mr-auto text-sm text-muted-foreground">
              {t("canvas.fixToGenerate")}
            </p>
          )}
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            {t("common.close")}
          </Button>
          <Button disabled={blocked} onClick={() => setGenerating(true)}>
            <IconPrinter data-icon="inline-start" />
            {t("canvas.generateEllipsis")}
          </Button>
        </DialogFooter>
        <GenerateDialog
          wristbandId={wristbandId}
          open={generating}
          onOpenChange={setGenerating}
        />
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
  savedAtMs,
  switcher,
}: {
  wristbandId: string
  sheetNo: number
  sheets: number
  onSheetChange: (sheetNo: number) => void
  savedAtMs: number
  switcher: ReactNode
}) {
  const [widthPx, setWidthPx] = useState(1600)
  const t = useT()
  const preview = useQuery(
    sheetPreviewQuery(wristbandId, sheetNo, widthPx, savedAtMs)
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
  savedAtMs,
  switcher,
}: {
  wristbandId: string
  rowNo: number
  total: number
  onRowChange: (rowNo: number) => void
  savedAtMs: number
  switcher: ReactNode
}) {
  const [widthPx, setWidthPx] = useState(1600)
  const t = useT()
  const preview = useQuery(
    recordPreviewQuery(wristbandId, rowNo, widthPx, savedAtMs)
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
      {preview.data?.problems.map((problem) => (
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
