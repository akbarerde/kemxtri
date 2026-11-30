import { useMemo, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { createFileRoute, useNavigate } from "@tanstack/react-router"
import { IconSearch } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@workspace/ui/components/alert-dialog"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { cn } from "@workspace/ui/lib/utils"

import { DocumentJournal } from "@/features/finance/document-journal"
import {
  allowsDecimals,
  formatQty,
  inputNumber,
  parseNumber,
} from "@/features/inventory/format"
import {
  opnameQuery,
  useDeleteOpname,
  usePostOpname,
  useSaveOpname,
} from "@/features/inventory/opname-queries"
import { OpnameStatusBadge } from "@/features/inventory/opname-status-badge"
import { translate, useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import type { OpnameDto, OpnameInput } from "@workspace/api-client"
import { toastError } from "@/lib/conflict"
import { useBaseVersion } from "@/lib/base-version"

export const Route = createFileRoute("/stock-opname/$opnameId")({
  loader: ({ context, params }) =>
    context.queryClient.ensureQueryData(opnameQuery(params.opnameId)),
  component: OpnamePage,
})

const ALL = "\u0000all"

function OpnamePage() {
  const { opnameId } = Route.useParams()
  const { data: opname } = useSuspenseQuery(opnameQuery(opnameId))
  // A fresh editor per opname and per status (posting reloads it).
  return <OpnameEditor key={`${opname.id}:${opname.status}`} opname={opname} />
}

/** The counts typed so far, by item id (text, in the UI language). */
type Counts = Partial<Record<string, string>>

/** A count as entered: blank = not counted; `null` = not a valid number. */
function readCount(text: string | undefined, uom: string, t: T) {
  if (!text || text.trim() === "") return undefined
  const value = parseNumber(text, t)
  if (value === null || (!allowsDecimals(uom) && !Number.isInteger(value))) {
    return null
  }
  return value
}

function OpnameEditor({ opname }: { opname: OpnameDto }) {
  const t = useT()
  const navigate = useNavigate()
  const posted = opname.status === "posted"
  const [note, setNote] = useState(opname.note)
  const [counts, setCounts] = useState<Counts>(() =>
    Object.fromEntries(
      opname.lines
        .filter((line) => line.counted !== null)
        .map((line) => [line.itemId, inputNumber(line.counted, t) || "0"])
    )
  )
  const [category, setCategory] = useState(ALL)
  const [filter, setFilter] = useState("")
  const [confirm, setConfirm] = useState<"post" | "delete" | null>(null)
  const base = useBaseVersion(opname.version)
  const save = useSaveOpname()
  const post = usePostOpname()
  const remove = useDeleteOpname()
  const busy = save.isPending || post.isPending || remove.isPending

  const categories = useMemo(
    () => [...new Set(opname.lines.map((line) => line.itemCategory))],
    [opname.lines]
  )
  const query = filter.trim().toLowerCase()
  const visible = opname.lines.filter(
    (line) =>
      (category === ALL || line.itemCategory === category) &&
      (!query ||
        line.itemName.toLowerCase().includes(query) ||
        line.itemCode.toLowerCase().includes(query))
  )

  const invalid = opname.lines.filter(
    (line) => readCount(counts[line.itemId], line.uom, t) === null
  )
  const input = (): OpnameInput => ({
    note: note.trim(),
    expectedVersion: base.get(),
    lines: opname.lines.flatMap((line) => {
      const counted = readCount(counts[line.itemId], line.uom, t)
      return typeof counted === "number"
        ? [{ itemId: line.itemId, counted }]
        : []
    }),
  })
  const changing = opname.lines.filter((line) => {
    const counted = readCount(counts[line.itemId], line.uom, t)
    return typeof counted === "number" && counted !== (line.onHand ?? 0)
  }).length

  function guard(): boolean {
    if (invalid.length > 0) {
      toast.error(translate("opname.invalidCounts", { count: invalid.length }))
      return false
    }
    return true
  }

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div className="flex flex-col gap-1">
          <div className="flex items-center gap-2">
            <h1 className="font-mono text-2xl font-semibold tracking-tight">
              {opname.number}
            </h1>
            <OpnameStatusBadge status={opname.status} />
          </div>
          <p className="text-sm text-muted-foreground">
            {posted
              ? t("opname.postedOn", {
                  date: t.dateTime(opname.postedAtMs ?? opname.createdAtMs),
                })
              : t("opname.draftHelp")}
          </p>
        </div>
        {!posted && (
          <div className="flex gap-2">
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              disabled={busy}
              onClick={() => setConfirm("delete")}
            >
              {t("common.delete")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => {
                if (!guard()) return
                save.mutate(
                  { id: opname.id, input: input() },
                  {
                    onSuccess: () => {
                      base.saved()
                      toast.success(translate("opname.saved"))
                    },
                    onError: (error) => toastError(error),
                  }
                )
              }}
            >
              {save.isPending && <Spinner data-icon="inline-start" />}
              {t("opname.saveDraft")}
            </Button>
            <Button
              size="sm"
              disabled={busy}
              onClick={() => guard() && setConfirm("post")}
            >
              {t("opname.post")}
            </Button>
          </div>
        )}
      </div>

      {posted && <DocumentJournal source="stock_opname" sourceId={opname.id} />}

      {(!posted || note) && (
        <Field className="max-w-xl">
          <FieldLabel htmlFor="opname-note">
            {t("inventory.optionalNote")}
          </FieldLabel>
          <Input
            id="opname-note"
            value={note}
            readOnly={posted}
            maxLength={160}
            onChange={(event) => setNote(event.target.value)}
          />
        </Field>
      )}

      <div className="flex flex-wrap items-center gap-2">
        <Select
          value={category}
          onValueChange={(value) => setCategory(value ?? ALL)}
          items={[
            { value: ALL, label: t("opname.allCategories") },
            ...categories.map((c) => ({ value: c, label: c })),
          ]}
        >
          <SelectTrigger
            size="sm"
            className="w-48"
            aria-label={t("inventory.category")}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectGroup>
              <SelectItem value={ALL}>{t("opname.allCategories")}</SelectItem>
              {categories.map((c) => (
                <SelectItem key={c} value={c}>
                  {c}
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
        <InputGroup className="h-8 w-64 max-w-full">
          <InputGroupAddon>
            <IconSearch />
          </InputGroupAddon>
          <InputGroupInput
            aria-label={t("inventory.filter")}
            placeholder={t("inventory.filterPlaceholder")}
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
          />
        </InputGroup>
        {!posted && (
          <span className="text-sm text-muted-foreground">
            {t("opname.changing", { count: changing })}
          </span>
        )}
      </div>

      <div className="overflow-hidden rounded-lg border">
        <Table>
          <TableHeader className="bg-muted">
            <TableRow>
              <TableHead>{t("inventory.code")}</TableHead>
              <TableHead>{t("inventory.item")}</TableHead>
              <TableHead>{t("inventory.category")}</TableHead>
              <TableHead>{t("inventory.uom")}</TableHead>
              <TableHead className="text-right">
                {posted ? t("opname.systemQty") : t("inventory.onHand")}
              </TableHead>
              <TableHead className="w-40 text-right">
                {t("opname.counted")}
              </TableHead>
              <TableHead className="text-right">
                {t("opname.difference")}
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {visible.length === 0 && (
              <TableRow>
                <TableCell
                  colSpan={7}
                  className="h-24 text-center text-muted-foreground"
                >
                  {t("inventory.noMatch")}
                </TableCell>
              </TableRow>
            )}
            {visible.map((line) => {
              const text = counts[line.itemId]
              const counted = posted
                ? (line.counted ?? undefined)
                : readCount(text, line.uom, t)
              const difference =
                typeof counted === "number"
                  ? counted - (line.onHand ?? 0)
                  : null
              return (
                <TableRow key={line.itemId}>
                  <TableCell className="font-mono text-xs text-muted-foreground">
                    {line.itemCode}
                  </TableCell>
                  <TableCell className="font-medium">{line.itemName}</TableCell>
                  <TableCell>
                    <Badge
                      variant="outline"
                      className="px-1.5 text-muted-foreground"
                    >
                      {line.itemCategory}
                    </Badge>
                  </TableCell>
                  <TableCell>{line.uom}</TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatQty(line.onHand, t)}
                  </TableCell>
                  <TableCell className="text-right">
                    {posted ? (
                      <span className="tabular-nums">
                        {formatQty(line.counted, t)}
                      </span>
                    ) : (
                      <Input
                        aria-label={t("opname.countedFor", {
                          name: line.itemName,
                        })}
                        aria-invalid={counted === null}
                        inputMode={
                          allowsDecimals(line.uom) ? "decimal" : "numeric"
                        }
                        autoComplete="off"
                        className="h-8 text-right tabular-nums"
                        placeholder="—"
                        value={text ?? ""}
                        disabled={busy}
                        onChange={(event) =>
                          setCounts((current) => ({
                            ...current,
                            [line.itemId]: event.target.value,
                          }))
                        }
                      />
                    )}
                  </TableCell>
                  <TableCell
                    className={cn(
                      "text-right tabular-nums",
                      difference !== null &&
                        difference < 0 &&
                        "text-destructive"
                    )}
                  >
                    {difference === null
                      ? "—"
                      : t.number(difference, {
                          signDisplay: "exceptZero",
                          maximumFractionDigits: 3,
                        })}
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </div>

      <AlertDialog
        open={confirm !== null}
        onOpenChange={(open) => !open && !busy && setConfirm(null)}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {confirm === "post"
                ? t("opname.postTitle", { number: opname.number })
                : t("opname.deleteTitle", { number: opname.number })}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {confirm === "post"
                ? t("opname.postQuestion", { count: changing })
                : t("opname.deleteQuestion")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={busy}>
              {t("common.cancel")}
            </AlertDialogCancel>
            <Button
              variant={confirm === "delete" ? "destructive" : "default"}
              disabled={busy}
              onClick={() => {
                if (confirm === "post") {
                  post.mutate(
                    { id: opname.id, input: input(), onSaved: base.saved },
                    {
                      onSuccess: () => {
                        toast.success(translate("opname.postedToast"))
                        setConfirm(null)
                      },
                      onError: (error) => {
                        toastError(error)
                        setConfirm(null)
                      },
                    }
                  )
                } else {
                  remove.mutate(opname.id, {
                    onSuccess: () => {
                      toast.success(translate("opname.deleted"))
                      void navigate({ to: "/stock-opname" })
                    },
                    onError: (error) => {
                      toastError(error)
                      setConfirm(null)
                    },
                  })
                }
              }}
            >
              {busy && <Spinner data-icon="inline-start" />}
              {confirm === "post" ? t("opname.post") : t("common.delete")}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
