import { useState } from "react"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import { Link, useNavigate } from "@tanstack/react-router"
import {
  IconCreditCard,
  IconPackageImport,
  IconPlus,
  IconReceipt,
  IconSearch,
  IconShoppingCart,
} from "@tabler/icons-react"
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
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "@workspace/ui/components/tabs"

import { formatMoney } from "@/features/inventory/format"
import { partnersQuery } from "@/features/partners/queries"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  BillPaymentStatus,
  PartnerDto,
  PurchaseKind,
  PurchaseStatus,
  SupplierSnapshot,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { PurchaseStatusBadge } from "./document-ui"
import {
  documentLink,
  formatDate,
  localDate,
  offsetMinutes,
  purchaseListQuery,
  purchasePage,
  usePurchaseMutation,
} from "./model"
import { RecordPicker } from "./record-picker"

const listInfo = {
  order: { icon: IconShoppingCart, empty: "purchasing.emptyOrders" },
  receipt: { icon: IconPackageImport, empty: "purchasing.emptyReceipts" },
  bill: { icon: IconReceipt, empty: "purchasing.emptyBills" },
  payment: { icon: IconCreditCard, empty: "purchasing.emptyPayments" },
} as const

const views: Record<PurchaseKind, Array<PurchaseStatus | BillPaymentStatus>> = {
  order: ["draft", "sent", "closed", "cancelled"],
  receipt: ["draft", "received", "void"],
  bill: ["draft", "posted", "unpaid", "partlyPaid", "paid", "overdue", "void"],
  payment: ["recorded", "void"],
}

export function PurchaseList({ kind }: { kind: PurchaseKind }) {
  const t = useT()
  const { data } = useSuspenseQuery(purchaseListQuery(kind))
  const [search, setSearch] = useState("")
  const [view, setView] = useState("all")
  const needle = search.trim().toLowerCase()
  const documents = data.filter(
    (doc) =>
      (view === "all" || doc.status === view || doc.paymentStatus === view) &&
      [doc.number, doc.supplier.code, doc.supplier.name].some((value) =>
        value.toLowerCase().includes(needle)
      )
  )
  const { icon: Icon, empty } = listInfo[kind]

  return (
    <div className="mx-auto flex w-full max-w-7xl flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t(purchasePage(kind).label)}
        </h1>
        {kind === "order" && <NewPurchaseOrder />}
      </div>
      {!data.length ? (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <Icon />
            </EmptyMedia>
            <EmptyTitle>{t("purchasing.noDocs")}</EmptyTitle>
            <EmptyDescription>{t(empty)}</EmptyDescription>
          </EmptyHeader>
          {kind !== "order" && (
            <EmptyContent>
              <Button
                variant="outline"
                nativeButton={false}
                render={
                  <Link
                    to={kind === "payment" ? "/bills" : "/purchase-orders"}
                  />
                }
              >
                {t(
                  kind === "payment"
                    ? "purchasing.billSource"
                    : "purchasing.orderSource"
                )}
              </Button>
            </EmptyContent>
          )}
        </Empty>
      ) : (
        <Tabs
          value={view}
          onValueChange={(value) => setView(String(value))}
          className="min-w-0 gap-3"
        >
          <div className="flex min-w-0 flex-wrap items-center justify-between gap-3">
            <div className="max-w-full min-w-0 overflow-x-auto">
              <TabsList variant="line" aria-label={t("purchasing.view")}>
                <TabsTrigger value="all">{t("common.all")}</TabsTrigger>
                {views[kind].map((status) => (
                  <TabsTrigger key={status} value={status}>
                    {t(`purchasing.status.${status}`)}
                  </TabsTrigger>
                ))}
              </TabsList>
            </div>
            <InputGroup className="w-full sm:w-64">
              <InputGroupAddon>
                <IconSearch />
              </InputGroupAddon>
              <InputGroupInput
                type="search"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                aria-label={t("purchasing.search")}
                placeholder={t("purchasing.search")}
              />
            </InputGroup>
          </div>
          <TabsContent value={view} className="min-w-0">
            {documents.length ? (
              <div className="overflow-hidden rounded-lg border">
                <Table>
                  <TableHeader className="bg-muted">
                    <TableRow>
                      <TableHead>{t("purchasing.number")}</TableHead>
                      <TableHead>{t("purchasing.date")}</TableHead>
                      <TableHead>{t("purchasing.supplier")}</TableHead>
                      {kind !== "receipt" && (
                        <TableHead className="text-right">
                          {t(
                            kind === "payment"
                              ? "purchasing.amount"
                              : "purchasing.total"
                          )}
                        </TableHead>
                      )}
                      <TableHead>{t("common.status")}</TableHead>
                      {kind === "bill" && (
                        <TableHead>{t("purchasing.paymentStatus")}</TableHead>
                      )}
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {documents.map((doc) => (
                      <TableRow key={doc.id}>
                        <TableCell>
                          <Link
                            {...documentLink(kind, doc.id)}
                            className="font-mono font-medium underline-offset-4 hover:underline"
                          >
                            {doc.number}
                          </Link>
                        </TableCell>
                        <TableCell className="tabular-nums">
                          {formatDate(doc.date, t)}
                        </TableCell>
                        <TableCell className="min-w-32 whitespace-normal">
                          {doc.supplier.name}
                        </TableCell>
                        {kind !== "receipt" && (
                          <TableCell className="text-right tabular-nums">
                            {formatMoney(doc.total, t)}
                          </TableCell>
                        )}
                        <TableCell>
                          <PurchaseStatusBadge status={doc.status} />
                        </TableCell>
                        {kind === "bill" && (
                          <TableCell>
                            {doc.paymentStatus ? (
                              <PurchaseStatusBadge status={doc.paymentStatus} />
                            ) : (
                              "—"
                            )}
                          </TableCell>
                        )}
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </div>
            ) : (
              <Empty className="border">
                <EmptyHeader>
                  <EmptyTitle>{t("purchasing.noMatches")}</EmptyTitle>
                </EmptyHeader>
              </Empty>
            )}
          </TabsContent>
        </Tabs>
      )}
    </div>
  )
}

export function SupplierPicker({
  id,
  supplier,
  disabled,
  onPick,
}: {
  id?: string
  supplier?: SupplierSnapshot
  disabled?: boolean
  onPick: (supplier: PartnerDto) => void
}) {
  const t = useT()
  const query = useQuery(partnersQuery("supplier"))
  return (
    <RecordPicker
      id={id}
      label={t("purchasing.selectSupplier")}
      searchLabel={t("purchasing.searchSupplier")}
      emptyLabel={t("purchasing.noSuppliers")}
      records={query.data?.filter((entry) => entry.active) ?? []}
      loading={query.isPending}
      error={query.isError ? commandErrorMessage(query.error) : undefined}
      selected={supplier?.id}
      disabled={disabled}
      unavailable={
        <Link to="/suppliers" className="text-sm underline underline-offset-4">
          {t("purchasing.manageSuppliers")}
        </Link>
      }
      trigger={
        supplier ? (
          <span className="truncate">
            {supplier.code} · {supplier.name}
          </span>
        ) : (
          <>
            <IconPlus data-icon="inline-start" />
            {t("purchasing.newOrder")}
          </>
        )
      }
      onPick={onPick}
    />
  )
}

function NewPurchaseOrder() {
  const navigate = useNavigate()
  const mutation = usePurchaseMutation()
  return (
    <SupplierPicker
      disabled={mutation.isPending}
      onPick={(supplier) =>
        mutation.mutate({
          run: async () => {
            const order = await commands.createPurchaseOrder(
              {
                supplierId: supplier.id,
                date: localDate(),
                expectedDate: null,
                notes: "",
                taxRateBp: null,
                lines: [],
              },
              offsetMinutes()
            )
            await navigate(documentLink("order", order.summary.id))
          },
        })
      }
    />
  )
}
