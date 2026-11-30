import { useEffect, useRef, useState } from "react"
import type { RefObject } from "react"
import {
  keepPreviousData,
  useQuery,
  useSuspenseQuery,
} from "@tanstack/react-query"
import { Link, useBlocker } from "@tanstack/react-router"
import { IconLayoutBoard, IconLockOpen, IconPrinter } from "@tabler/icons-react"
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
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { PreviewDialog } from "./preview-dialog"
import { columnFor } from "./element"
import { layoutQuery } from "./queries"
import { useCanvasShortcuts } from "./shortcuts"
import { SidePanel } from "./side-panel"
import { RowNavigator } from "./row-navigator"
import { Toolbar, ToolButton } from "./toolbar"
import { useCanvasEditor } from "./use-canvas-editor"
import { Workspace } from "./workspace"
import { artworkQuery } from "@/features/artwork/queries"
import type { Artwork } from "@/features/artwork/queries"
import { UnlockDataButton } from "@/features/dataset/lock-banner"
import { canGenerate } from "@/features/generate/batch-generate-dialog"
import { GenerateDialog } from "@/features/generate/generate-dialog"
import {
  dataQuery,
  rowsPageQuery,
  useLockData,
} from "@/features/dataset/queries"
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

  return (
    <CanvasEditor
      key={wristbandId}
      wristband={wristband}
      artwork={artwork}
      data={data}
      layout={layout}
    />
  )
}

interface CanvasEditorProps {
  wristband: WristbandDto
  artwork: Artwork
  data: Data
  layout: LayoutDto_Serialize
}

/** Footer, its gap above, and the window inset below the editor. */
const BOTTOM_GAP_PX = 74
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

function CanvasEditor({ wristband, artwork, data, layout }: CanvasEditorProps) {
  const t = useT()
  const [selectedRow, setRowNo] = useState(1)
  const rowNo = Math.min(selectedRow, data.rowCount)
  const [previewing, setPreviewing] = useState(false)
  const [generating, setGenerating] = useState(false)
  const [preparingGenerate, setPreparingGenerate] = useState(false)
  const [preparingLock, setPreparingLock] = useState(false)
  const lock = useLockData()
  const readOnly = data.locked || lock.isPending
  const editor = useCanvasEditor({
    wristband,
    layout,
    columns: data.columns,
    readOnly,
  })
  useCanvasShortcuts(editor)
  const shell = useRef<HTMLDivElement>(null)
  const height = useFillHeight(shell)
  const { dirty, saving, saveForExit } = editor
  const guardClose = dirty || saving

  const lockCanvas = async () => {
    if (preparingLock || readOnly) return
    setPreparingLock(true)
    try {
      if (!(await saveForExit())) return
      await lock.mutateAsync(wristband.id)
      toast.success(t("data.manuallyLocked"))
    } catch (error) {
      toast.error(commandErrorMessage(error))
    } finally {
      setPreparingLock(false)
    }
  }

  // Generate prints the saved layout, so pending edits are saved first.
  const openGenerate = async () => {
    if (preparingGenerate) return
    setPreparingGenerate(true)
    try {
      if (await saveForExit()) setGenerating(true)
    } catch (error) {
      toast.error(commandErrorMessage(error))
    } finally {
      setPreparingGenerate(false)
    }
  }

  const blocker = useBlocker({
    shouldBlockFn: async () => guardClose && !(await saveForExit()),
    enableBeforeUnload: false,
    withResolver: true,
  })
  // Flush pending edits before closing; ask before discarding a failed save.
  const [closing, setClosing] = useState(false)
  useEffect(() => {
    if (!guardClose) return
    let stop: (() => void) | undefined
    let disposed = false
    let handlingClose = false
    onWindowCloseRequested((event) => {
      event.preventDefault()
      if (handlingClose) return
      handlingClose = true
      void saveForExit()
        .then((saved) => (saved ? destroyWindow() : setClosing(true)))
        .catch((error: unknown) => toast.error(commandErrorMessage(error)))
        .finally(() => {
          handlingClose = false
        })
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
  }, [guardClose, saveForExit])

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
      <div
        ref={shell}
        data-canvas-editor
        style={{ height }}
        className="@container/editor grid min-h-0 grid-rows-[auto_minmax(0,1fr)] overflow-hidden rounded-xl border bg-card"
      >
        <Toolbar
          editor={editor}
          columns={data.columns}
          onPreview={() => setPreviewing(true)}
          lockAction={
            data.locked ? (
              <UnlockDataButton wristband={wristband} iconOnly />
            ) : (
              // The icon shows the state (open: editable), the label the action.
              <ToolButton
                variant="outline"
                label={t("data.lock")}
                disabled={preparingLock}
                onClick={() => void lockCanvas()}
              >
                <IconLockOpen aria-hidden />
              </ToolButton>
            )
          }
        />
        <Workspace
          editor={editor}
          revision={`${wristband.updatedAtMs}-${artwork.sha256}-${artwork.fit}`}
          values={values}
          rowNavigation={
            <RowNavigator
              rowNo={rowNo}
              total={data.rowCount}
              onChange={setRowNo}
              className="shrink-0 text-foreground"
            />
          }
        >
          {editor.selected.length > 0 && (
            <SidePanel editor={editor} columns={columnNames} values={values} />
          )}
        </Workspace>
      </div>

      <footer className="sticky bottom-0 z-20 -mx-4 -mb-4 flex min-h-[calc(var(--header-height)+1px)] shrink-0 items-center justify-end gap-2 border-t bg-background px-4 py-2 lg:-mx-6 lg:-mb-6 lg:px-6">
        {/* The canvas saves itself; Ctrl+S saves at once. */}
        {saving && (
          <p
            role="status"
            className="mr-auto flex items-center gap-2 text-sm text-muted-foreground"
          >
            <Spinner />
            {t("canvas.saving")}
          </p>
        )}
        <Button
          disabled={
            !canGenerate(wristband) ||
            editor.elements.length === 0 ||
            preparingGenerate
          }
          onClick={() => void openGenerate()}
        >
          {preparingGenerate ? (
            <Spinner data-icon="inline-start" />
          ) : (
            <IconPrinter data-icon="inline-start" />
          )}
          {t("canvas.generateEllipsis")}
        </Button>
      </footer>

      <GenerateDialog
        wristbandId={wristband.id}
        open={generating}
        onOpenChange={setGenerating}
      />

      <PreviewDialog
        wristbandId={wristband.id}
        name={wristband.name}
        elements={editor.elements}
        total={data.rowCount}
        rowNo={rowNo}
        onRowChange={setRowNo}
        open={previewing}
        onOpenChange={setPreviewing}
      />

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
