import { useSuspenseQuery } from "@tanstack/react-query"
import { Link, createFileRoute, useNavigate } from "@tanstack/react-router"
import { IconClipboardCheck, IconPlus } from "@tabler/icons-react"
import { toast } from "sonner"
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
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import { formatMoney } from "@/features/inventory/format"
import { OpnameStatusBadge } from "@/features/inventory/opname-status-badge"
import {
  opnamesQuery,
  useCreateOpname,
} from "@/features/inventory/opname-queries"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/stock-opname/")({
  loader: ({ context }) => context.queryClient.ensureQueryData(opnamesQuery),
  component: StockOpnamePage,
})

/** Every Stock Opname, newest first, and New opname. */
function StockOpnamePage() {
  const { data: opnames } = useSuspenseQuery(opnamesQuery)
  const create = useCreateOpname()
  const navigate = useNavigate()
  const t = useT()
  const newButton = (size: "sm" | "default") => (
    <Button
      size={size}
      disabled={create.isPending}
      onClick={() =>
        create.mutate("", {
          onSuccess: (opname) =>
            void navigate({
              to: "/stock-opname/$opnameId",
              params: { opnameId: opname.id },
            }),
          onError: (error) => toast.error(commandErrorMessage(error)),
        })
      }
    >
      {create.isPending ? (
        <Spinner data-icon="inline-start" />
      ) : (
        <IconPlus data-icon="inline-start" />
      )}
      {t("opname.new")}
    </Button>
  )

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {t("nav.stockOpname")}
          </h1>
          <p className="text-sm text-muted-foreground">
            {t("opname.description")}
          </p>
        </div>
        {opnames.length > 0 && newButton("sm")}
      </div>
      {opnames.length > 0 ? (
        <div className="overflow-hidden rounded-lg border">
          <Table>
            <TableHeader className="bg-muted">
              <TableRow>
                <TableHead>{t("opname.number")}</TableHead>
                <TableHead>{t("opname.date")}</TableHead>
                <TableHead>{t("common.status")}</TableHead>
                <TableHead className="text-right">
                  {t("opname.countedItems")}
                </TableHead>
                <TableHead className="text-right">
                  {t("opname.differenceValue")}
                </TableHead>
                <TableHead>{t("inventory.note")}</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {opnames.map((opname) => (
                <TableRow key={opname.id}>
                  <TableCell>
                    <Link
                      to="/stock-opname/$opnameId"
                      params={{ opnameId: opname.id }}
                      className="font-mono font-medium underline-offset-4 hover:underline"
                    >
                      {opname.number}
                    </Link>
                  </TableCell>
                  <TableCell className="tabular-nums">
                    {t.dateTime(opname.postedAtMs ?? opname.createdAtMs)}
                  </TableCell>
                  <TableCell>
                    <OpnameStatusBadge status={opname.status} />
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {t.count(opname.countedItems)}
                  </TableCell>
                  <TableCell className="text-right tabular-nums">
                    {opname.status === "posted"
                      ? formatMoney(opname.differenceValue, t)
                      : "—"}
                  </TableCell>
                  <TableCell className="max-w-64 truncate text-muted-foreground">
                    {opname.note || "—"}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconClipboardCheck />
            </EmptyMedia>
            <EmptyTitle>{t("opname.emptyTitle")}</EmptyTitle>
            <EmptyDescription>{t("opname.emptyDescription")}</EmptyDescription>
          </EmptyHeader>
          <EmptyContent>{newButton("default")}</EmptyContent>
        </Empty>
      )}
    </div>
  )
}
