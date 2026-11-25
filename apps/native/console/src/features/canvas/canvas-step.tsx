import { useEffect, useMemo, useState } from "react"
import {
  keepPreviousData,
  useQuery,
  useSuspenseQuery,
} from "@tanstack/react-query"
import { Link, useBlocker } from "@tanstack/react-router"
import { IconDeviceFloppy, IconEye, IconLayoutBoard } from "@tabler/icons-react"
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
import { Spinner } from "@workspace/ui/components/spinner"
import { cn } from "@workspace/ui/lib/utils"

import { AddElementMenu } from "./add-element-menu"
import type { AddChoice } from "./add-element-menu"
import { CanvasStage } from "./canvas-stage"
import { ElementInspector } from "./element-inspector"
import { PreviewDialog } from "./preview-dialog"
import { RowNavigator } from "./row-navigator"
import { columnFor, elementLabel, fromDto, newQr, newText } from "./element"
import type { CanvasElement } from "./element"
import {
  layoutQuery,
  presetElements,
  shapeQuery,
  useSaveLayout,
} from "./queries"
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
import { translateMessage } from "@/lib/i18n/error-match"

const MAX_ELEMENTS = 20

/** The Canvas tab: place text and QR elements on the artwork. */
export function CanvasStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: artwork } = useSuspenseQuery(artworkQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const { data: layout } = useSuspenseQuery(layoutQuery(wristbandId))
  // Kept here: the editor starts afresh after every save.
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
        // A fresh draft after every save.
        key={savedAtMs ?? "new"}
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

function CanvasEditor({
  wristband,
  artwork,
  data,
  layout,
  rowNo,
  onRowChange,
  onPreview,
}: CanvasEditorProps) {
  const saved = useMemo(() => layout.elements.map(fromDto), [layout])
  const [draft, setDraft] = useState<Array<CanvasElement>>(saved)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const save = useSaveLayout()
  const t = useT()
  const readOnly = data.locked
  const dirty = JSON.stringify(draft) !== JSON.stringify(saved)

  const blocker = useBlocker({
    shouldBlockFn: () => dirty && !save.isPending,
    enableBeforeUnload: false,
    withResolver: true,
  })
  // Closing the window asks too, only while there is something to lose.
  const [closing, setClosing] = useState(false)
  const guardClose = dirty && !save.isPending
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
  const total = data.rowCount
  // The previous row stays on the canvas while the next one loads.
  const row = useQuery({
    ...rowsPageQuery(wristband.id, rowNo - 1, 1),
    placeholderData: keepPreviousData,
  })
  const cells = row.data ? (row.data.rows[0]?.cells ?? []) : undefined
  // null: the column is missing; undefined: the first row is loading.
  const values = draft.map((el) => {
    const name = columnFor(el, columnNames)
    if (name === null) return null
    return cells && (cells[columnNames.indexOf(name)] ?? "")
  })
  const selectedIndex = draft.findIndex((el) => el.id === selectedId)
  const selected = selectedIndex >= 0 ? draft[selectedIndex] : null

  const update = (el: CanvasElement) =>
    setDraft((d) => d.map((e) => (e.id === el.id ? el : e)))
  const updateWith = (
    id: string,
    change: (el: CanvasElement) => CanvasElement
  ) => setDraft((d) => d.map((e) => (e.id === id ? change(e) : e)))
  const remove = (id: string) => {
    setDraft((d) => d.filter((e) => e.id !== id))
    setSelectedId(null)
  }

  const add = (choice: AddChoice, column: string) => {
    const place = (added: Array<CanvasElement>) => {
      if (draft.length + added.length > MAX_ELEMENTS) {
        toast.error(t("error.canvas.maxElements"))
        return
      }
      setDraft((d) => [...d, ...added])
      setSelectedId(added.at(-1)?.id ?? null)
    }
    if (choice === "text") return place([newText(column, crypto.randomUUID())])
    if (choice === "qr") return place([newQr(column, crypto.randomUUID())])
    const withQr = draft.some((el) => el.kind.kind === "qr")
    presetElements(wristband.id, choice, column, withQr)
      .then((elements) => place(elements.map(fromDto)))
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  const submit = () =>
    save.mutate(
      { wristbandId: wristband.id, elements: draft },
      {
        onSuccess: () => {
          toast.success(t("canvas.saved"))
          onPreview()
        },
        onError: (error) => toast.error(commandErrorMessage(error)),
      }
    )

  return (
    <div className="flex flex-col gap-6">
      {readOnly && <LockBanner wristband={wristband} />}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <AddElementMenu
            columns={data.columns}
            onAdd={add}
            disabled={readOnly}
          />
          <RowNavigator rowNo={rowNo} total={total} onChange={onRowChange} />
        </div>
        <div className="flex items-center gap-3">
          <Button
            variant="outline"
            disabled={layout.savedAtMs === null}
            onClick={onPreview}
          >
            <IconEye data-icon="inline-start" />
            {t("canvas.preview")}
          </Button>
          {!readOnly && (
            <div className="flex items-center gap-3">
              {dirty && (
                <span className="text-sm text-muted-foreground">
                  {t("canvas.unsaved")}
                </span>
              )}
              <Button disabled={!dirty || save.isPending} onClick={submit}>
                {save.isPending ? (
                  <Spinner data-icon="inline-start" />
                ) : (
                  <IconDeviceFloppy data-icon="inline-start" />
                )}
                {t("common.save")}
              </Button>
            </div>
          )}
        </div>
      </div>

      <div className="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_20rem]">
        <section className="flex flex-col gap-4 rounded-xl border bg-card p-4">
          <CanvasStage
            wristbandId={wristband.id}
            name={wristband.name}
            revision={`${wristband.updatedAtMs}-${artwork.sha256}-${artwork.fit}`}
            securityCut={wristband.securityCut}
            elements={draft}
            values={values}
            selectedId={selectedId}
            onSelect={setSelectedId}
            onUpdate={updateWith}
            onDelete={remove}
            readOnly={readOnly}
          />
          <ElementList
            elements={draft}
            selectedId={selectedId}
            onSelect={setSelectedId}
          />
        </section>
        <aside className="rounded-xl border bg-card p-4">
          {selected ? (
            <SelectedInspector
              key={selected.id}
              element={selected}
              value={values[selectedIndex]}
              columns={columnNames}
              onChange={update}
              onDelete={() => remove(selected.id)}
              readOnly={readOnly}
            />
          ) : (
            <p className="text-sm text-muted-foreground">
              {draft.length === 0
                ? t("canvas.hintEmpty")
                : t("canvas.hintSelect")}
            </p>
          )}
        </aside>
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

/** The inspector with the engine's verdict on the current row's value. */
function SelectedInspector({
  element,
  value,
  ...props
}: {
  element: CanvasElement
  /** null: the column is missing; undefined: the row is loading. */
  value: string | null | undefined
  columns: ReadonlyArray<string>
  onChange: (element: CanvasElement) => void
  onDelete: () => void
  readOnly: boolean
}) {
  const shape = useQuery({
    ...shapeQuery(element, value ?? ""),
    enabled: typeof value === "string",
  })
  const t = useT()
  const problem =
    value === null
      ? t("canvas.notInData", { column: element.column })
      : shape.data?.problem
        ? translateMessage(shape.data.problem, t)
        : null
  return <ElementInspector element={element} problem={problem} {...props} />
}

/** Every element by name, so hidden or off-band ones can be selected. */
function ElementList({
  elements,
  selectedId,
  onSelect,
}: {
  elements: Array<CanvasElement>
  selectedId: string | null
  onSelect: (id: string) => void
}) {
  const t = useT()
  if (elements.length === 0) return null
  return (
    <ul className="flex flex-wrap gap-2" aria-label={t("canvas.elements")}>
      {elements.map((el, i) => (
        <li key={el.id}>
          <Button
            variant="outline"
            size="sm"
            aria-pressed={el.id === selectedId}
            className={cn(
              el.id === selectedId &&
                "border-primary bg-primary/10 hover:bg-primary/15 dark:border-primary dark:bg-primary/10 dark:hover:bg-primary/15"
            )}
            onClick={() => onSelect(el.id)}
          >
            <span className="text-muted-foreground tabular-nums">{i + 1}</span>
            {elementLabel(el, t)}
          </Button>
        </li>
      ))}
    </ul>
  )
}
