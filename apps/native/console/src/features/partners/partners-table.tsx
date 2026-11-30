import { useMemo, useState } from "react"
import { IconSearch, IconTrash } from "@tabler/icons-react"
import { createColumnHelper, useTable } from "@tanstack/react-table"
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
import {
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@workspace/ui/components/dropdown-menu"
import { FieldError } from "@workspace/ui/components/field"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { useDeletePartners, useSetPartnerActive } from "./queries"
import {
  DataTable,
  DataTablePagination,
} from "@/components/data-table/data-table"
import {
  DataTableColumnsMenu,
  DataTableToolbar,
  DataTableViews,
  RowActions,
  selectColumn,
} from "@/components/data-table/data-table-toolbar"
import { dataTableFeatures } from "@/components/data-table/features"
import type { DataTableFeatures } from "@/components/data-table/features"
import { translate, useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import type { PartnerDto } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { toastError } from "@/lib/conflict"

const columnHelper = createColumnHelper<DataTableFeatures, PartnerDto>()
type View = "all" | "active" | "inactive"

const contactCell = {
  cellClassName: "max-w-48 wrap-anywhere whitespace-normal",
}

function buildColumns(
  onEdit: (row: PartnerDto) => void,
  onToggle: (row: PartnerDto) => void,
  onDelete: (rows: Array<PartnerDto>) => void,
  toggling: boolean,
  t: T
) {
  return columnHelper.columns([
    selectColumn<PartnerDto>(),
    columnHelper.accessor("code", {
      header: t("partners.code"),
      cell: ({ getValue }) => (
        <span className="font-mono text-xs">{getValue()}</span>
      ),
      meta: contactCell,
    }),
    columnHelper.accessor("name", {
      header: t("common.name"),
      cell: ({ row }) => (
        <>
          <div className="font-medium">{row.original.name}</div>
          {row.original.contactPerson && (
            <div className="text-xs text-muted-foreground">
              {row.original.contactPerson}
            </div>
          )}
        </>
      ),
      enableHiding: false,
      meta: contactCell,
    }),
    columnHelper.accessor("phone", {
      header: t("partners.phone"),
      cell: ({ getValue }) => getValue() || "—",
      meta: contactCell,
    }),
    columnHelper.accessor("email", {
      header: t("partners.email"),
      cell: ({ getValue }) => getValue() || "—",
      meta: contactCell,
    }),
    columnHelper.accessor("city", {
      header: t("partners.city"),
      cell: ({ getValue }) => getValue() || "—",
      meta: contactCell,
    }),
    columnHelper.accessor("paymentTermsDays", {
      header: t("partners.paymentTerms"),
      cell: ({ row }) =>
        row.original.paymentTermsDays === 0
          ? t("partners.cash")
          : t("partners.days", { count: row.original.paymentTermsDays }),
      meta: { className: "text-right tabular-nums" },
    }),
    columnHelper.accessor("active", {
      header: t("common.status"),
      cell: ({ row }) => (
        <Badge variant={row.original.active ? "secondary" : "outline"}>
          {t(row.original.active ? "partners.active" : "partners.inactive")}
        </Badge>
      ),
    }),
    columnHelper.display({
      id: "actions",
      cell: ({ row: { original } }) => (
        <RowActions label={t("common.actionsFor", { name: original.name })}>
          <DropdownMenuGroup>
            <DropdownMenuItem onClick={() => onEdit(original)}>
              {t("common.editEllipsis")}
            </DropdownMenuItem>
            <DropdownMenuItem
              disabled={toggling}
              onClick={() => onToggle(original)}
            >
              {t(original.active ? "partners.deactivate" : "partners.activate")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
          <DropdownMenuSeparator />
          <DropdownMenuGroup>
            <DropdownMenuItem
              variant="destructive"
              onClick={() => onDelete([original])}
            >
              {t("common.delete")}
            </DropdownMenuItem>
          </DropdownMenuGroup>
        </RowActions>
      ),
      enableHiding: false,
      meta: { className: "w-px" },
    }),
  ])
}

export function PartnersTable({
  rows,
  onEdit,
}: {
  rows: Array<PartnerDto>
  onEdit: (row: PartnerDto) => void
}) {
  const t = useT()
  const [view, setView] = useState<View>("all")
  const [filter, setFilter] = useState("")
  const [toDelete, setToDelete] = useState<Array<PartnerDto> | null>(null)
  const { mutate: setActive, isPending: toggling } = useSetPartnerActive()
  const activeCount = rows.filter((row) => row.active).length
  const query = filter.trim().toLowerCase()
  const visible = useMemo(
    () =>
      rows.filter(
        (row) =>
          (view === "all" || row.active === (view === "active")) &&
          (!query ||
            [
              row.code,
              row.name,
              row.contactPerson,
              row.phone,
              row.email,
              row.city,
            ].some((value) => value.toLowerCase().includes(query)))
      ),
    [rows, view, query]
  )
  const columns = useMemo(
    () =>
      buildColumns(
        onEdit,
        (row) =>
          setActive(
            { id: row.id, active: !row.active },
            {
              onSuccess: (partner) =>
                toast.success(
                  translate(
                    partner.active
                      ? "partners.activated"
                      : "partners.deactivated"
                  )
                ),
              onError: (error) => toastError(error),
            }
          ),
        setToDelete,
        toggling,
        t
      ),
    [onEdit, setActive, toggling, t]
  )
  const table = useTable({
    features: dataTableFeatures,
    data: visible,
    columns,
    getRowId: (row) => row.id,
    enableRowSelection: true,
    initialState: { pagination: { pageIndex: 0, pageSize: 10 } },
  })
  const selected = table.getSelectedRowModel().rows.map((row) => row.original)
  const restart = () => {
    table.resetRowSelection()
    table.setPageIndex(0)
  }

  return (
    <div className="@container/data-table flex min-w-0 flex-col gap-4">
      <DataTableToolbar>
        <DataTableViews
          value={view}
          showZeroCounts
          onValueChange={(next) => {
            setView(next)
            restart()
          }}
          views={[
            { value: "all", label: t("common.all"), count: rows.length },
            {
              value: "active",
              label: t("partners.active"),
              count: activeCount,
            },
            {
              value: "inactive",
              label: t("partners.inactive"),
              count: rows.length - activeCount,
            },
          ]}
        />
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <InputGroup className="w-56 max-w-full">
            <InputGroupAddon>
              <IconSearch />
            </InputGroupAddon>
            <InputGroupInput
              aria-label={t("partners.filter")}
              placeholder={t("partners.filterPlaceholder")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value)
                restart()
              }}
            />
          </InputGroup>
          {selected.length > 0 && (
            <Button
              variant="outline"
              size="sm"
              className="text-destructive"
              onClick={() => setToDelete(selected)}
            >
              <IconTrash data-icon="inline-start" />
              {t("common.deleteCount", { count: selected.length })}
            </Button>
          )}
          <DataTableColumnsMenu table={table} />
        </div>
      </DataTableToolbar>
      <DataTable table={table} emptyMessage={t("partners.noMatch")} />
      <DataTablePagination table={table} />
      {toDelete && (
        <DeletePartnersDialog
          partners={toDelete}
          onDone={(deleted) => {
            setToDelete(null)
            if (deleted) restart()
          }}
        />
      )}
    </div>
  )
}

function DeletePartnersDialog({
  partners,
  onDone,
}: {
  partners: Array<PartnerDto>
  onDone: (deleted: boolean) => void
}) {
  const remove = useDeletePartners()
  const t = useT()
  const count = partners.length

  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !remove.isPending) onDone(false)
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle className="wrap-anywhere">
            {count === 1
              ? t("partners.deleteNamed", { name: partners[0].name })
              : t("partners.deleteMany", { count })}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {t("partners.deleteWarning")}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {remove.error && (
          <FieldError>{commandErrorMessage(remove.error)}</FieldError>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={remove.isPending}>
            {t("common.cancel")}
          </AlertDialogCancel>
          <Button
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(
                partners.map(({ id }) => id),
                {
                  onSuccess: () => {
                    toast.success(translate("partners.deleted", { count }))
                    onDone(true)
                  },
                }
              )
            }
          >
            {remove.isPending && <Spinner data-icon="inline-start" />}
            {t("common.delete")}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
