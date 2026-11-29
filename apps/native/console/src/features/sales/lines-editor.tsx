import { useQuery } from "@tanstack/react-query"
import { IconPlus, IconTrash } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Input } from "@workspace/ui/components/input"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import { formatMoney } from "@/features/inventory/format"
import { wristbandsQuery } from "@/features/projects/queries"
import { useT } from "@/lib/i18n"
import type { SalesDocumentDto_Serialize as SalesDocumentDto } from "@/lib/ipc/bindings"

import { lineSen, parseQuantity } from "./amounts"
import { snapshotLabel } from "./documents"
import { availableQuantity, lineInput, newLine } from "./draft-data"
import type { Draft, EditableLine } from "./draft-data"
import { SalesSelect } from "./select-field"

export function LinesEditor({
  document,
  draft,
  disabled,
  onChange,
}: {
  document: SalesDocumentDto
  draft: Draft
  disabled: boolean
  onChange: (patch: Partial<Draft>) => void
}) {
  const t = useT()
  const { kind, project, projectDeleted } = document.summary
  const linked = kind === "order" && draft.projectId !== ""
  const wristbandQuery = useQuery({
    ...wristbandsQuery(draft.projectId),
    enabled: linked && !(project?.id === draft.projectId && projectDeleted),
    networkMode: "always",
  })
  const wristbands = wristbandQuery.data ?? []
  const update = (id: string, patch: Partial<EditableLine>) =>
    onChange({
      lines: draft.lines.map((line) =>
        line.id === id ? { ...line, ...patch } : line
      ),
    })

  if (kind === "delivery" || kind === "invoice") {
    return (
      <FulfillmentLines
        kind={kind}
        document={document}
        draft={draft}
        disabled={disabled}
        onChange={onChange}
      />
    )
  }

  return (
    <section
      aria-label={t("sales.lines")}
      className="flex min-w-0 flex-col gap-3"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="font-heading text-base font-medium">
          {t("sales.lines")}
        </h2>
        <Button
          variant="outline"
          size="sm"
          disabled={disabled}
          onClick={() => onChange({ lines: [...draft.lines, newLine()] })}
        >
          <IconPlus data-icon="inline-start" />
          {t("sales.addLine")}
        </Button>
      </div>
      {linked && wristbandQuery.isError && (
        <p role="alert" className="text-sm text-destructive">
          {t("sales.wristbandsUnavailable")}
        </p>
      )}
      <div className="min-w-0 rounded-xl border">
        {draft.lines.length === 0 ? (
          <p className="px-4 py-5 text-sm text-muted-foreground">
            {t("sales.noLines")}
          </p>
        ) : (
          <Table>
            <TableHeader className="bg-muted/50">
              <TableRow>
                <TableHead>{t("common.description")}</TableHead>
                {linked && <TableHead>{t("sales.wristband")}</TableHead>}
                <TableHead className="text-right">
                  {t("sales.quantity")}
                </TableHead>
                <TableHead className="text-right">{t("sales.price")}</TableHead>
                <TableHead className="text-right">
                  {t("sales.discountPercent")}
                </TableHead>
                <TableHead className="text-right">
                  {t("sales.amount")}
                </TableHead>
                <TableHead>
                  <span className="sr-only">{t("common.delete")}</span>
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {draft.lines.map((line, index) => {
                const position = index + 1
                const label = (field: string) =>
                  t("sales.lineField", { field, position })
                const input = lineInput(line, t)
                const amount = input
                  ? Number(
                      lineSen(input.quantity, input.price, input.discountBp)
                    ) / 100
                  : null
                const items = [
                  { value: "", label: t("sales.noWristband") },
                  ...wristbands.map((entry) => ({
                    value: entry.id,
                    label: entry.name,
                  })),
                ]
                if (
                  line.wristband &&
                  !items.some((entry) => entry.value === line.wristband?.id)
                ) {
                  items.push({
                    value: line.wristband.id,
                    label: snapshotLabel(
                      t,
                      line.wristband.name,
                      line.wristbandDeleted
                    ),
                  })
                }
                return (
                  <TableRow key={line.id}>
                    <TableCell className="min-w-44">
                      <Input
                        aria-label={label(t("common.description"))}
                        value={line.description}
                        maxLength={160}
                        disabled={disabled}
                        onChange={(event) =>
                          update(line.id, { description: event.target.value })
                        }
                      />
                    </TableCell>
                    {linked && (
                      <TableCell className="w-44 min-w-36">
                        <SalesSelect
                          label={label(t("sales.wristband"))}
                          value={line.wristband?.id ?? ""}
                          items={items}
                          className="w-full"
                          disabled={disabled}
                          onChange={(id) => {
                            const entry = wristbands.find(
                              (wristband) => wristband.id === id
                            )
                            if (entry) {
                              const description = Array.from(
                                [entry.name, entry.material]
                                  .filter(Boolean)
                                  .join(" · ")
                              )
                                .slice(0, 160)
                                .join("")
                              update(line.id, {
                                wristband: { id, name: entry.name },
                                wristbandDeleted: false,
                                description,
                                quantity: String(entry.quantity),
                              })
                            } else if (!id) {
                              update(line.id, {
                                wristband: null,
                                wristbandDeleted: false,
                              })
                            }
                          }}
                        />
                      </TableCell>
                    )}
                    <TableCell className="w-24 min-w-20">
                      <Input
                        aria-label={label(t("sales.quantity"))}
                        value={line.quantity}
                        inputMode="numeric"
                        disabled={disabled}
                        className="text-right tabular-nums"
                        onChange={(event) =>
                          update(line.id, { quantity: event.target.value })
                        }
                      />
                    </TableCell>
                    <TableCell className="w-32 min-w-28">
                      <Input
                        aria-label={label(t("sales.price"))}
                        value={line.price}
                        inputMode="decimal"
                        placeholder="0"
                        disabled={disabled}
                        className="text-right tabular-nums"
                        onChange={(event) =>
                          update(line.id, { price: event.target.value })
                        }
                      />
                    </TableCell>
                    <TableCell className="w-24 min-w-20">
                      <Input
                        aria-label={label(t("sales.discount"))}
                        value={line.discount}
                        inputMode="decimal"
                        placeholder="0"
                        disabled={disabled}
                        className="text-right tabular-nums"
                        onChange={(event) =>
                          update(line.id, { discount: event.target.value })
                        }
                      />
                    </TableCell>
                    <TableCell className="w-28 text-right tabular-nums">
                      {amount === null ? "—" : formatMoney(amount, t)}
                    </TableCell>
                    <TableCell className="w-10">
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        disabled={disabled}
                        aria-label={t("sales.removeLine", { position })}
                        onClick={() =>
                          onChange({
                            lines: draft.lines.filter(
                              (entry) => entry.id !== line.id
                            ),
                          })
                        }
                      >
                        <IconTrash />
                      </Button>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        )}
      </div>
    </section>
  )
}

function FulfillmentLines({
  kind,
  document,
  draft,
  disabled,
  onChange,
}: {
  kind: "delivery" | "invoice"
  document: SalesDocumentDto
  draft: Draft
  disabled: boolean
  onChange: (patch: Partial<Draft>) => void
}) {
  const t = useT()
  return (
    <section
      aria-label={t("sales.lines")}
      className="flex min-w-0 flex-col gap-3"
    >
      <h2 className="font-heading text-base font-medium">{t("sales.lines")}</h2>
      <div className="min-w-0 rounded-xl border">
        <Table>
          <TableHeader className="bg-muted/50">
            <TableRow>
              <TableHead>{t("common.description")}</TableHead>
              <TableHead className="text-right">
                {t("sales.remaining")}
              </TableHead>
              <TableHead className="text-right">
                {t("sales.quantity")}
              </TableHead>
              <TableHead className="text-right">{t("sales.price")}</TableHead>
              <TableHead className="text-right">
                {t("sales.discountPercent")}
              </TableHead>
              <TableHead className="text-right">{t("sales.amount")}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {document.progress.map((row, index) => {
              const { line } = row
              const value = draft.quantities[line.id] ?? ""
              const available = availableQuantity(kind, row)
              const quantity = parseQuantity(value, t, true)
              const invalid = quantity === null || quantity > available
              return (
                <TableRow key={line.id}>
                  <TableCell className="min-w-44 wrap-anywhere whitespace-normal">
                    {line.description}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {t.count(available)}
                  </TableCell>
                  <TableCell className="w-24 min-w-20">
                    <Input
                      aria-label={t("sales.lineField", {
                        field: t("sales.quantity"),
                        position: index + 1,
                      })}
                      aria-invalid={invalid || undefined}
                      value={value}
                      inputMode="numeric"
                      placeholder="0"
                      disabled={disabled || (available === 0 && !value)}
                      className="text-right tabular-nums"
                      onChange={(event) =>
                        onChange({
                          quantities: {
                            ...draft.quantities,
                            [line.id]: event.target.value,
                          },
                        })
                      }
                    />
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {formatMoney(line.price, t)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {t.number(line.discountBp / 100)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {invalid
                      ? "—"
                      : formatMoney(
                          Number(
                            lineSen(quantity, line.price, line.discountBp)
                          ) / 100,
                          t
                        )}
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </div>
    </section>
  )
}

export function ReadOnlyLines({ document }: { document: SalesDocumentDto }) {
  const t = useT()
  const isOrder = document.summary.kind === "order"
  const linked = isOrder && document.summary.project !== null
  const progressByLine = new Map(
    document.progress.map((row) => [row.line.id, row])
  )

  return (
    <section
      aria-label={t("sales.lines")}
      className="flex min-w-0 flex-col gap-3"
    >
      <h2 className="font-heading text-base font-medium">{t("sales.lines")}</h2>
      <div className="min-w-0 rounded-xl border">
        <Table>
          <TableHeader className="bg-muted/50">
            <TableRow>
              <TableHead>{t("common.description")}</TableHead>
              {linked && <TableHead>{t("sales.wristband")}</TableHead>}
              <TableHead className="text-right">
                {t(isOrder ? "sales.ordered" : "sales.quantity")}
              </TableHead>
              {isOrder && (
                <TableHead className="text-right">
                  {t("sales.delivered")}
                </TableHead>
              )}
              {isOrder && (
                <TableHead className="text-right">
                  {t("sales.invoiced")}
                </TableHead>
              )}
              <TableHead className="text-right">{t("sales.price")}</TableHead>
              <TableHead className="text-right">
                {t("sales.discountPercent")}
              </TableHead>
              <TableHead className="text-right">{t("sales.amount")}</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {document.lines.map((line) => {
              const progress = progressByLine.get(line.id)
              return (
                <TableRow key={line.id}>
                  <TableCell className="min-w-44 wrap-anywhere whitespace-normal">
                    {line.description}
                  </TableCell>
                  {linked && (
                    <TableCell className="wrap-anywhere whitespace-normal">
                      {line.wristband
                        ? snapshotLabel(
                            t,
                            line.wristband.name,
                            line.wristbandDeleted
                          )
                        : "—"}
                    </TableCell>
                  )}
                  <TableCell className="text-right tabular-nums">
                    {t.count(line.quantity)}
                  </TableCell>
                  {isOrder && (
                    <TableCell className="text-right tabular-nums">
                      {t.count(progress?.delivered ?? 0)}
                    </TableCell>
                  )}
                  {isOrder && (
                    <TableCell className="text-right tabular-nums">
                      {t.count(progress?.invoiced ?? 0)}
                    </TableCell>
                  )}
                  <TableCell className="text-right tabular-nums">
                    {formatMoney(line.price, t)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {t.number(line.discountBp / 100)}
                  </TableCell>
                  <TableCell className="text-right font-medium tabular-nums">
                    {formatMoney(line.amount, t)}
                  </TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
      </div>
    </section>
  )
}
