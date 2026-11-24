import { useMemo, useState } from "react"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import { Link, useBlocker } from "@tanstack/react-router"
import {
  IconChevronLeft,
  IconChevronRight,
  IconDeviceFloppy,
  IconLayoutBoard,
} from "@tabler/icons-react"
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
import { ButtonGroup } from "@workspace/ui/components/button-group"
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
import { formatCount } from "@/lib/format"
import type { LayoutDto_Serialize, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const MAX_ELEMENTS = 20

/** The Canvas tab: place text and QR elements on the artwork. */
export function CanvasStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: artwork } = useSuspenseQuery(artworkQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const { data: layout } = useSuspenseQuery(layoutQuery(wristbandId))

  if (!artwork || data.source === null) {
    const params = { projectId: wristband.projectId, wristbandId }
    return (
      <Empty className="border border-dashed">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconLayoutBoard />
          </EmptyMedia>
          <EmptyTitle>Add artwork and data first</EmptyTitle>
          <EmptyDescription>
            The canvas places fields from the data on the artwork.
          </EmptyDescription>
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
              Go to Artwork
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
              Go to Data
            </Button>
          )}
        </EmptyContent>
      </Empty>
    )
  }

  return (
    <CanvasEditor
      // A fresh draft after every save.
      key={layout.savedAtMs ?? "new"}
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

function CanvasEditor({ wristband, artwork, data, layout }: CanvasEditorProps) {
  const saved = useMemo(() => layout.elements.map(fromDto), [layout])
  const [draft, setDraft] = useState<Array<CanvasElement>>(saved)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [rowNo, setRowNo] = useState(1)
  const save = useSaveLayout()
  const readOnly = data.locked
  const dirty = JSON.stringify(draft) !== JSON.stringify(saved)

  const blocker = useBlocker({
    shouldBlockFn: () => dirty && !save.isPending,
    enableBeforeUnload: false,
    withResolver: true,
  })

  const columnNames = data.columns.map((c) => c.name)
  const total = data.rowCount
  const row = useQuery(rowsPageQuery(wristband.id, rowNo - 1, 1))
  const cells = row.data?.rows[0]?.cells ?? []
  const values = draft.map((el) => {
    const name = columnFor(el, columnNames)
    return name === null ? null : (cells[columnNames.indexOf(name)] ?? "")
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
        toast.error("A layout can have at most 20 elements.")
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
        onSuccess: () => toast.success("Canvas saved"),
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
          <RowNavigator rowNo={rowNo} total={total} onChange={setRowNo} />
        </div>
        {!readOnly && (
          <div className="flex items-center gap-3">
            {dirty && (
              <span className="text-sm text-muted-foreground">
                Unsaved changes
              </span>
            )}
            <Button disabled={!dirty || save.isPending} onClick={submit}>
              {save.isPending ? (
                <Spinner data-icon="inline-start" />
              ) : (
                <IconDeviceFloppy data-icon="inline-start" />
              )}
              Save
            </Button>
          </div>
        )}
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
              value={values[selectedIndex] ?? null}
              columns={columnNames}
              onChange={update}
              onDelete={() => remove(selected.id)}
              readOnly={readOnly}
            />
          ) : (
            <p className="text-sm text-muted-foreground">
              {draft.length === 0
                ? "Add a text or a QR code, then pick the column it shows."
                : "Select an element to edit it. Drag it to move, or use the arrow keys (Shift: 1 mm)."}
            </p>
          )}
        </aside>
      </div>

      <AlertDialog
        open={blocker.status === "blocked"}
        onOpenChange={(open) => {
          if (!open) blocker.reset?.()
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Leave without saving?</AlertDialogTitle>
            <AlertDialogDescription>
              Your canvas changes will be lost.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Stay</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => blocker.proceed?.()}
            >
              Leave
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
  value: string | null
  columns: ReadonlyArray<string>
  onChange: (element: CanvasElement) => void
  onDelete: () => void
  readOnly: boolean
}) {
  const shape = useQuery({
    ...shapeQuery(element, value ?? ""),
    enabled: value !== null,
  })
  const problem =
    value === null
      ? `“${element.column}” is not in the data.`
      : (shape.data?.problem ?? null)
  return <ElementInspector element={element} problem={problem} {...props} />
}

/** ◀ row n of total ▶ */
function RowNavigator({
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
  if (elements.length === 0) return null
  return (
    <ul className="flex flex-wrap gap-2" aria-label="Elements">
      {elements.map((el, i) => (
        <li key={el.id}>
          <Button
            variant="outline"
            size="sm"
            aria-pressed={el.id === selectedId}
            className={cn(
              el.id === selectedId && "border-primary bg-primary/5"
            )}
            onClick={() => onSelect(el.id)}
          >
            <span className="text-muted-foreground tabular-nums">{i + 1}</span>
            {elementLabel(el)}
          </Button>
        </li>
      ))}
    </ul>
  )
}
