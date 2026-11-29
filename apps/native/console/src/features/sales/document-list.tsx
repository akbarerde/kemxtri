import { useMemo, useState } from "react"
import { IconFileDescription, IconPlus, IconSearch } from "@tabler/icons-react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { Link, useNavigate } from "@tanstack/react-router"
import { createColumnHelper, useTable } from "@tanstack/react-table"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"

import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableToolbar,
  DataTableViews,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { formatMoney } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  InvoicePaymentStatus,
  SalesKind,
  SalesStatus,
  SalesSummaryDto_Serialize as SalesSummaryDto,
} from "@/lib/ipc/bindings"

import { CustomerPicker } from "./customer-picker"
import {
  documentLink,
  documentTypes,
  paymentStatuses,
  salesDate,
  snapshotLabel,
  statusLabel,
  utcOffsetMinutes,
} from "./documents"
import { salesListQuery, useSalesMutation } from "./queries"
import { SalesSelect } from "./select-field"
import { StatusBadge } from "./status-badge"

const column = createColumnHelper<DataTableFeatures, SalesSummaryDto>()
const wrapped = { cellClassName: "max-w-64 wrap-anywhere whitespace-normal" }
const numeric = { className: "text-right tabular-nums" }

function columnsFor(kind: SalesKind, t: T) {
  return column.columns([
    column.accessor("number", {
      header: t("sales.number"),
      cell: ({ row: { original } }) => (
        <Link
          {...documentLink(kind, original.id)}
          className="rounded-xs font-mono font-medium underline-offset-4 hover:underline focus-visible:ring-2 focus-visible:ring-ring"
        >
          {original.number}
        </Link>
      ),
    }),
    column.accessor("date", {
      header: t("sales.date"),
      cell: ({ getValue }) => salesDate(t, getValue()),
    }),
    column.accessor((doc) => doc.customer.name, {
      id: "customer",
      header: t("sales.customer"),
      meta: wrapped,
      cell: ({ row: { original } }) => (
        <>
          <div className="font-medium">{original.customer.name}</div>
          <div className="font-mono text-xs text-muted-foreground">
            {original.customer.code}
          </div>
        </>
      ),
    }),
    ...(kind === "order"
      ? [
          column.accessor((doc) => doc.project?.name ?? "", {
            id: "project",
            header: t("sales.project"),
            meta: wrapped,
            cell: ({ row: { original }, getValue }) =>
              getValue()
                ? snapshotLabel(t, getValue(), original.projectDeleted)
                : "—",
          }),
        ]
      : []),
    column.accessor("total", {
      header: t(kind === "payment" ? "sales.amount" : "sales.total"),
      meta: numeric,
      cell: ({ getValue }) => formatMoney(getValue(), t),
    }),
    column.accessor("status", {
      header: t("common.status"),
      cell: ({ getValue }) => <StatusBadge status={getValue()} />,
    }),
    ...(kind === "invoice"
      ? [
          column.accessor("paymentStatus", {
            header: t("sales.paymentStatus"),
            cell: ({ getValue }) => {
              const status = getValue()
              return status ? <StatusBadge status={status} /> : "—"
            },
          }),
        ]
      : []),
  ])
}

export function DocumentList({ kind }: { kind: SalesKind }) {
  const t = useT()
  const navigate = useNavigate()
  const { data: rows } = useSuspenseQuery(salesListQuery(kind))
  const [newOpen, setNewOpen] = useState(false)
  const create = useSalesMutation<string>()
  const [view, setView] = useState<"all" | SalesStatus>("all")
  const [filter, setFilter] = useState("")
  const [payment, setPayment] = useState<"all" | InvoicePaymentStatus>("all")
  const term = filter.trim().toLowerCase()
  const visible = useMemo(
    () =>
      rows.filter(
        (doc) =>
          (view === "all" || doc.status === view) &&
          (payment === "all" || doc.paymentStatus === payment) &&
          [
            doc.number,
            doc.customer.name,
            doc.customer.code,
            doc.project?.name ?? "",
          ].some((text) => text.toLowerCase().includes(term))
      ),
    [rows, term, view, payment]
  )
  const columns = useMemo(() => columnsFor(kind, t), [kind, t])
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })

  const newLabel =
    kind === "quotation" || kind === "order"
      ? t(kind === "quotation" ? "sales.newQuotation" : "sales.newOrder")
      : undefined
  const add = newLabel ? (
    <Button onClick={() => setNewOpen(true)}>
      <IconPlus data-icon="inline-start" />
      {newLabel}
    </Button>
  ) : null
  const title = t(documentTypes[kind].title)

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-5 p-4 lg:p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {title}
        </h1>
        {rows.length > 0 && add}
      </div>
      {rows.length ? (
        <div className="@container/data-table flex min-w-0 flex-col gap-4">
          <DataTableToolbar>
            <DataTableViews
              value={view}
              onValueChange={(next) => {
                setView(next)
                table.setPageIndex(0)
              }}
              views={[
                { value: "all", label: t("common.all"), count: rows.length },
                ...documentTypes[kind].statuses.map((status) => ({
                  value: status,
                  label: statusLabel(t, status),
                  count: rows.filter((row) => row.status === status).length,
                })),
              ]}
            />
            <div className="flex min-w-0 flex-wrap items-center gap-2">
              {kind === "invoice" && (
                <SalesSelect
                  value={payment}
                  label={t("sales.paymentStatus")}
                  items={[
                    { value: "all", label: t("sales.paymentFilter") },
                    ...paymentStatuses.map((status) => ({
                      value: status,
                      label: statusLabel(t, status),
                    })),
                  ]}
                  onChange={(value) => {
                    setPayment(value)
                    table.setPageIndex(0)
                  }}
                />
              )}
              <InputGroup className="w-56 max-w-full">
                <InputGroupAddon>
                  <IconSearch />
                </InputGroupAddon>
                <InputGroupInput
                  aria-label={t("sales.searchDocuments")}
                  placeholder={t(
                    kind === "order"
                      ? "sales.searchOrdersPlaceholder"
                      : "sales.searchPlaceholder"
                  )}
                  value={filter}
                  onChange={(event) => {
                    setFilter(event.target.value)
                    table.setPageIndex(0)
                  }}
                />
              </InputGroup>
            </div>
          </DataTableToolbar>
          <DataTable table={table} emptyMessage={t("sales.noMatch")} />
          <DataTablePagination table={table} />
        </div>
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconFileDescription />
            </EmptyMedia>
            <EmptyTitle>{t("sales.noDocuments")}</EmptyTitle>
            {kind === "delivery" && (
              <EmptyDescription>
                {t("sales.makeDeliveryFromOrder")}
              </EmptyDescription>
            )}
            {kind === "invoice" && (
              <EmptyDescription>
                {t("sales.makeInvoiceFromOrder")}
              </EmptyDescription>
            )}
            {kind === "payment" && (
              <EmptyDescription>
                {t("sales.makePaymentFromInvoice")}
              </EmptyDescription>
            )}
          </EmptyHeader>
          {add && <EmptyContent>{add}</EmptyContent>}
        </Empty>
      )}
      {newOpen && newLabel && (
        <CustomerPicker
          title={t("sales.chooseCustomer")}
          submitLabel={newLabel}
          busy={create.isPending}
          onClose={() => setNewOpen(false)}
          onSelect={(customer) =>
            create.mutate(
              () =>
                commands.salesCreateDraft(
                  kind,
                  customer.id,
                  utcOffsetMinutes()
                ),
              {
                onSuccess: (id) => {
                  setNewOpen(false)
                  void navigate(documentLink(kind, id))
                },
              }
            )
          }
        />
      )}
    </div>
  )
}
