import { useEffect, useRef, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Separator } from "@workspace/ui/components/separator"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { PreflightList } from "./preflight-list"
import { recordPreviewQuery } from "./queries"
import type { CanvasElement } from "./element"
import { RowNavigator } from "./row-navigator"
import { formatCount } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"

const STEP_PX = 200

/** Device pixels for the container width, in steps to limit re-renders. */
const renderWidth = (cssWidth: number) =>
  Math.min(
    4000,
    Math.max(
      400,
      Math.ceil((cssWidth * window.devicePixelRatio) / STEP_PX) * STEP_PX
    )
  )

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
 * Each row's wristband exactly as it prints (rendered by the engine from the
 * saved canvas), and the problems the canvas has with any row.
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
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-5xl">
        <DialogHeader>
          <DialogTitle>Preview</DialogTitle>
          <DialogDescription>
            {name}: row {formatCount(rowNo)} as it prints, with the saved
            canvas.
          </DialogDescription>
        </DialogHeader>
        <div className="flex max-h-[70vh] flex-col gap-4 overflow-y-auto">
          <RecordImage
            wristbandId={wristbandId}
            rowNo={rowNo}
            savedAtMs={savedAtMs}
          />
          <RowNavigator rowNo={rowNo} total={total} onChange={onRowChange} />
          <Separator />
          <section className="flex flex-col gap-3">
            <h3 className="font-heading font-medium">Checks over all rows</h3>
            <PreflightList
              wristbandId={wristbandId}
              elements={elements}
              total={total}
              savedAtMs={savedAtMs}
            />
          </section>
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function RecordImage({
  wristbandId,
  rowNo,
  savedAtMs,
}: {
  wristbandId: string
  rowNo: number
  savedAtMs: number
}) {
  const container = useRef<HTMLDivElement>(null)
  const [widthPx, setWidthPx] = useState(0)
  useEffect(() => {
    const element = container.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) =>
      setWidthPx(renderWidth(entry.contentRect.width))
    )
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  const preview = useQuery({
    ...recordPreviewQuery(wristbandId, rowNo, widthPx, savedAtMs),
    enabled: widthPx > 0,
  })

  return (
    <div ref={container} className="flex flex-col gap-2">
      {preview.data ? (
        <img
          src={`data:image/png;base64,${preview.data.image.pngBase64}`}
          alt={`Row ${rowNo} as it prints`}
          className="aspect-225/20 w-full rounded-sm ring-1 ring-foreground/10"
        />
      ) : preview.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(preview.error)}
        </p>
      ) : (
        <Skeleton className="aspect-225/20 w-full rounded-sm" />
      )}
      {preview.data?.problems.map((problem) => (
        <p
          key={problem}
          className="flex items-center gap-1.5 text-sm text-destructive"
          data-slot="row-problem"
        >
          <IconAlertTriangle className="size-4 shrink-0" />
          {problem}
        </p>
      ))}
    </div>
  )
}
