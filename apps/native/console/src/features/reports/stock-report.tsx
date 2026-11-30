import { useState } from "react"
import { useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Spinner } from "@workspace/ui/components/spinner"

import { localOffset, rupiah } from "@/features/finance/format"
import {
  formatMoney,
  formatQty,
  stockStatus,
} from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import { api, useWriteMutation } from "@workspace/api-client"
import type { MovementKindDto, StockReportDto } from "@workspace/api-client"
import { ReportPage } from "./report-page"
import {
  ReportSection,
  ReportSummary,
  ReportTable,
  Snapshot,
} from "./report-ui"
import { toastError } from "@/lib/conflict"
import { useIsOwner } from "@/lib/role"

const kindLabels = {
  in: "inventory.stockIn",
  out: "inventory.stockOut",
  production: "inventory.kindProduction",
  opname: "inventory.kindOpname",
} as const satisfies Record<MovementKindDto, MessageKey>

export function StockReportPage() {
  return (
    <ReportPage titleKey="nav.report.stock" load={api.stockReport}>
      {(report, printing) => <StockBody report={report} printing={printing} />}
    </ReportPage>
  )
}

function StockBody({
  report,
  printing,
}: {
  report: StockReportDto
  printing: boolean
}) {
  const t = useT()
  const isOwner = useIsOwner()
  // Same rule as the Inventory page: out of stock, or at/below a set minimum.
  const lowStock = report.items.filter((item) => stockStatus(item) !== "in")
  const movements = Object.keys(kindLabels).flatMap((kind) =>
    report.movements.filter((row) => row.kind === kind)
  )
  return (
    <>
      <Card size="sm">
        <CardHeader>
          <CardTitle>{t("reports.reconciliation")}</CardTitle>
        </CardHeader>
        <CardContent>
          <ReportSummary
            className="rounded-none border-0 p-0"
            items={[
              {
                label: t("inventory.stockValue"),
                value: rupiah(report.stockValueSen, t),
              },
              {
                label: t("reports.inventoryBooks"),
                value: rupiah(report.inventoryBooksSen, t),
              },
              {
                label: t("reports.difference"),
                value: rupiah(report.differenceSen, t),
                emphasize: true,
              },
            ]}
          />
        </CardContent>
        {!printing && report.differenceSen !== "0" && (
          <CardFooter>
            {isOwner && <OpeningAction difference={report.differenceSen} />}
          </CardFooter>
        )}
      </Card>
      <ReportSection title={t("reports.currentStock")}>
        <ReportTable
          rows={report.items}
          rowKey={(item) => item.id}
          columns={[
            {
              label: t("reports.item"),
              cell: (item) => <Snapshot code={item.code} name={item.name} />,
            },
            { label: t("inventory.uom"), cell: (item) => item.uom },
            {
              label: t("inventory.onHand"),
              numeric: true,
              cell: (item) => formatQty(item.onHand, t),
            },
            {
              label: t("inventory.reserved"),
              numeric: true,
              cell: (item) => formatQty(item.reserved, t),
            },
            {
              label: t("inventory.available"),
              numeric: true,
              cell: (item) => formatQty(item.available, t),
            },
            {
              label: t("inventory.avgCost"),
              numeric: true,
              cell: (item) => formatMoney(item.avgCost, t),
            },
            {
              label: t("inventory.value"),
              numeric: true,
              cell: (item) => formatMoney(item.stockValue, t),
            },
          ]}
        />
      </ReportSection>
      <ReportSection title={t("reports.movements")}>
        <ReportTable
          rows={movements}
          rowKey={(row) => row.id}
          empty={t("reports.noMovements")}
          columns={[
            {
              label: t("inventory.movement"),
              cell: (row) => t(kindLabels[row.kind]),
            },
            {
              label: t("finance.date"),
              cell: (row) =>
                row.recordedAtMs === null ? "—" : t.date(row.recordedAtMs),
            },
            {
              label: t("reports.item"),
              cell: (row) => (
                <Snapshot code={row.itemCode} name={row.itemName} />
              ),
            },
            {
              label: t("inventory.reference"),
              cell: (row) => row.reference || "—",
            },
            {
              label: t("inventory.quantity"),
              numeric: true,
              cell: (row) => formatQty(row.quantity, t),
            },
            {
              label: t("inventory.value"),
              numeric: true,
              cell: (row) => formatMoney(row.value, t),
            },
          ]}
        />
      </ReportSection>
      <ReportSection title={t("inventory.lowStock")}>
        <ReportTable
          rows={lowStock}
          rowKey={(item) => item.id}
          empty={t("reports.noLowStock")}
          columns={[
            {
              label: t("reports.item"),
              cell: (item) => <Snapshot code={item.code} name={item.name} />,
            },
            { label: t("inventory.uom"), cell: (item) => item.uom },
            {
              label: t("inventory.available"),
              numeric: true,
              cell: (item) => formatQty(item.available, t),
            },
            {
              label: t("inventory.minStock"),
              numeric: true,
              cell: (item) => formatQty(item.minStock, t),
            },
          ]}
        />
      </ReportSection>
    </>
  )
}

function OpeningAction({ difference }: { difference: string }) {
  const t = useT()
  const client = useQueryClient()
  const [open, setOpen] = useState(false)
  const posting = useWriteMutation({
    networkMode: "always",
    mutationFn: () => api.postInventoryOpening(localOffset()),
    onSuccess: async (id) => {
      setOpen(false)
      if (id) toast.success(t("reports.openingPosted"))
      await Promise.all([
        client.invalidateQueries({ queryKey: ["reports"] }),
        client.invalidateQueries({ queryKey: ["finance"] }),
      ])
    },
    onError: (error) => toastError(error),
  })
  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (!posting.isPending) setOpen(next)
      }}
    >
      <AlertDialogTrigger render={<Button size="sm" />}>
        {t("reports.postDifference")}
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("reports.postDifference")}</AlertDialogTitle>
          <AlertDialogDescription>
            {t("reports.confirmOpening", { amount: rupiah(difference, t) })}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel disabled={posting.isPending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <Button disabled={posting.isPending} onClick={() => posting.mutate()}>
            {posting.isPending && <Spinner data-icon="inline-start" />}
            {t("reports.postDifference")}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
