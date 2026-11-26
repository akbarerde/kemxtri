import { useEffect, useRef, useState } from "react"
import type { RefObject } from "react"
import {
  keepPreviousData,
  useQuery,
  useSuspenseQuery,
} from "@tanstack/react-query"
import { Link, useBlocker } from "@tanstack/react-router"
import { IconLayoutBoard } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { PreviewDialog } from "./preview-dialog"
import { columnFor, fromDto } from "./element"
import { layoutQuery } from "./queries"
import { useCanvasShortcuts } from "./shortcuts"
import { SidePanel } from "./side-panel"
import { Toolbar } from "./toolbar"
import { useCanvasEditor } from "./use-canvas-editor"
import { Workspace } from "./workspace"
import { artworkQuery } from "@/features/artwork/queries"
import type { Artwork } from "@/features/artwork/queries"
import { LockBanner } from "@/features/dataset/lock-banner"
import { dataQuery, rowsPageQuery } from "@/features/dataset/queries"
import type { Data } from "@/features/dataset/queries"
import { wristbandQuery } from "@/features/projects/queries"
import type { LayoutDto_Serialize, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { destroyWindow, onWindowCloseRequested } from "@/lib/ipc/window"
import { useT } from "@/lib/i18n"

/** The Canvas tab: place text and QR elements on the artwork. */
export function CanvasStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: artwork } = useSuspenseQuery(artworkQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const { data: layout } = useSuspenseQuery(layoutQuery(wristbandId))
  // Kept here so the Preview opens on the same row.
  const [rowNo, setRowNo] = useState(1)
  const [previewing, setPreviewing] = useState(false)
  const t = useT()

  if (!artwork || data.source === null) {
    const params = { projectId: wristband.projectId, wristbandId }
    return (
      <Empty className="border border-dashed">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconLayoutBoard />
          </EmptyMedia>
          <EmptyTitle>{t("canvas.needsTitle")}</EmptyTitle>
          <EmptyDescription>{t("canvas.needsDescription")}</EmptyDescription>
        </EmptyHeader>
        <EmptyContent className="flex-row justify-center">
          {!artwork && (
            <Button
              variant="outline"
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/artwork"
                  params={params}
                />
              }
            >
              {t("canvas.goToArtwork")}
            </Button>
          )}
          {data.source === null && (
            <Button
              variant="outline"
              render={
                <Link
                  to="/projects/$projectId/wristbands/$wristbandId/data"
                  params={params}
                />
              }
            >
              {t("canvas.goToData")}
            </Button>
          )}
        </EmptyContent>
      </Empty>
    )
  }

  const savedAtMs = layout.savedAtMs
  return (
    <>
      <CanvasEditor
        wristband={wristband}
        artwork={artwork}
        data={data}
        layout={layout}
        rowNo={Math.min(rowNo, data.rowCount)}
        onRowChange={setRowNo}
        onPreview={() => setPreviewing(true)}
      />
      {savedAtMs !== null && (
        <PreviewDialog
          wristbandId={wristbandId}
          name={wristband.name}
          elements={layout.elements.map(fromDto)}
          savedAtMs={savedAtMs}
          total={data.rowCount}
          rowNo={Math.min(rowNo, data.rowCount)}
          onRowChange={setRowNo}
          open={previewing}
          onOpenChange={setPreviewing}
        />
      )}
    </>
  )
}

interface CanvasEditorProps {
  wristband: WristbandDto
  artwork: Artwork
  data: Data
  layout: LayoutDto_Serialize
  rowNo: number
  onRowChange: (rowNo: number) => void
  /** Opens the Preview of the saved canvas. */
  onPreview: () => void
}

/** Pixels kept free under the editor (page padding and the inset). */
const BOTTOM_GAP_PX = 32
const MIN_HEIGHT_PX = 420

/** The height that fills the window from `ref`'s top. */
function useFillHeight(ref: RefObject<HTMLElement | null>): number {
  const [height, setHeight] = useState(MIN_HEIGHT_PX)
  useEffect(() => {
    const measure = () => {
      const top = ref.current?.getBoundingClientRect().top ?? 0
      setHeight(
        Math.max(
          MIN_HEIGHT_PX,
          Math.floor(window.innerHeight - top - BOTTOM_GAP_PX)
        )
      )
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(document.body)
    window.addEventListener("resize", measure)
    return () => {
      observer.disconnect()
      window.removeEventListener("resize", measure)
    }
  }, [ref])
  return height
}

function CanvasEditor({
  wristband,
  artwork,
  data,
  layout,
  rowNo,
  onRowChange,
  onPreview,
}: CanvasEditorProps) {
  const t = useT()
  const readOnly = data.locked
  const editor = useCanvasEditor({
    wristband,
    layout,
    readOnly,
    onSaved: onPreview,
  })
  useCanvasShortcuts(editor)
  const shell = useRef<HTMLDivElement>(null)
  const height = useFillHeight(shell)
  const { dirty } = editor

  const blocker = useBlocker({
    shouldBlockFn: () => dirty && !editor.saving,
    enableBeforeUnload: false,
    withResolver: true,
  })
  // Closing the window asks too, only while there is something to lose.
  const [closing, setClosing] = useState(false)
  const guardClose = dirty && !editor.saving
  useEffect(() => {
    if (!guardClose) return
    let stop: (() => void) | undefined
    let disposed = false
    onWindowCloseRequested((event) => {
      event.preventDefault()
      setClosing(true)
    })
      .then((unlisten) => {
        if (disposed) unlisten()
        else stop = unlisten
      })
      .catch(() => {})
    return () => {
      disposed = true
      stop?.()
    }
  }, [guardClose])

  const columnNames = data.columns.map((c) => c.name)
  // The previous row stays on the canvas while the next one loads.
  const row = useQuery({
    ...rowsPageQuery(wristband.id, rowNo - 1, 1),
    placeholderData: keepPreviousData,
  })
  const cells = row.data ? (row.data.rows[0]?.cells ?? []) : undefined
  // null: the column is missing; undefined: the first row is loading.
  const values = editor.elements.map((el) => {
    const name = columnFor(el, columnNames)
    if (name === null) return null
    return cells && (cells[columnNames.indexOf(name)] ?? "")
  })

  return (
    <div className="flex flex-col gap-4">
      {readOnly && <LockBanner wristband={wristband} />}
      <div
        ref={shell}
        style={{ height }}
        className="@container/editor grid min-h-0 grid-rows-[auto_minmax(0,1fr)] overflow-hidden rounded-xl border bg-card"
      >
        <Toolbar
          editor={editor}
          columns={data.columns}
          rowNo={rowNo}
          total={data.rowCount}
          onRowChange={onRowChange}
          onPreview={layout.savedAtMs === null ? null : onPreview}
        />
        <div className="grid min-h-0 grid-cols-[minmax(0,1fr)_18rem]">
          <Workspace
            editor={editor}
            revision={`${wristband.updatedAtMs}-${artwork.sha256}-${artwork.fit}`}
            values={values}
          />
          <SidePanel editor={editor} columns={columnNames} values={values} />
        </div>
      </div>

      <AlertDialog
        open={blocker.status === "blocked" || closing}
        onOpenChange={(open) => {
          if (open) return
          blocker.reset?.()
          setClosing(false)
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("canvas.leaveTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("canvas.leaveDescription")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("canvas.stay")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                if (closing) {
                  destroyWindow().catch((error: unknown) =>
                    toast.error(commandErrorMessage(error))
                  )
                } else {
                  blocker.proceed?.()
                }
              }}
            >
              {t("canvas.leave")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
