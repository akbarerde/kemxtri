import { useMemo, useState } from "react"
import { Link } from "@tanstack/react-router"
import {
  FlexRender,
  createColumnHelper,
  tableFeatures,
  useTable,
} from "@tanstack/react-table"
import { IconTag } from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"

import { formatQuantity } from "./quantity"
import {
  STATUS_LABELS,
  STATUS_TABS,
  TAB_LABELS,
  countByStatus,
  filterByStatus,
} from "./status"
import type { StatusTab } from "./status"
import { WristbandQuickView } from "./wristband-quick-view"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { formatDate } from "@/lib/format"

const features = tableFeatures({})
const columnHelper = createColumnHelper<typeof features, WristbandDto>()

function buildColumns(showProject: boolean) {
  return columnHelper.columns([
    columnHelper.accessor("name", {
      header: "Wristband",
      cell: ({ row }) => <WristbandQuickView row={row.original} />,
    }),
    ...(showProject
      ? [
          columnHelper.accessor("projectName", {
            header: "Project",
            cell: ({ row }) => (
              <Link
                to="/projects/$projectId"
                params={{ projectId: row.original.projectId }}
                className="underline-offset-4 hover:underline"
              >
                {row.original.projectName}
              </Link>
            ),
          }),
        ]
      : []),
    columnHelper.accessor("category", {
      header: "Category",
      cell: ({ getValue }) => <Badge variant="outline">{getValue()}</Badge>,
    }),
    columnHelper.accessor("quantity", {
      header: () => <span className="block text-right">Qty</span>,
      cell: ({ getValue }) => (
        <span className="block text-right tabular-nums">
          {formatQuantity(getValue())}
        </span>
      ),
    }),
    columnHelper.accessor("securityCut", {
      header: "Security cut",
      cell: ({ getValue }) => (getValue() === "left" ? "Left" : "Right"),
    }),
    columnHelper.display({
      id: "addOns",
      header: "Add-ons",
      cell: ({ row }) => {
        const { qrCode, sequentialNumber } = row.original
        if (!qrCode && !sequentialNumber) {
          return <span className="text-muted-foreground">—</span>
        }
        return (
          <div className="flex gap-1">
            {qrCode && <Badge variant="secondary">QR</Badge>}
            {sequentialNumber && <Badge variant="secondary">No.</Badge>}
          </div>
        )
      },
    }),
    columnHelper.accessor("status", {
      header: "Status",
      cell: ({ getValue }) => STATUS_LABELS[getValue()],
    }),
    columnHelper.accessor("updatedAtMs", {
      header: "Updated",
      cell: ({ getValue }) => (
        <span className="tabular-nums">{formatDate(getValue())}</span>
      ),
    }),
  ])
}

interface WristbandsTableProps {
  rows: Array<WristbandDto>
  /** Adds a Project column, for lists that span projects. */
  showProject: boolean
  /** Shown in the empty state, for example an "Add wristband" button. */
  emptyAction?: React.ReactNode
}

/** Wristbands with status tabs and a quick view per row. */
export function WristbandsTable({
  rows,
  showProject,
  emptyAction,
}: WristbandsTableProps) {
  const [tab, setTab] = useState<StatusTab>("all")
  const counts = countByStatus(rows)
  const visible = useMemo(() => filterByStatus(rows, tab), [rows, tab])
  const columns = useMemo(() => buildColumns(showProject), [showProject])
  const table = useTable({
    features,
    data: visible,
    columns,
    getRowId: (row) => row.id,
  })

  if (rows.length === 0) {
    return (
      <Empty className="border">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconTag />
          </EmptyMedia>
          <EmptyTitle>No wristbands yet</EmptyTitle>
          <EmptyDescription>
            Add a wristband with its category, quantity and add-ons.
          </EmptyDescription>
        </EmptyHeader>
        {emptyAction && <EmptyContent>{emptyAction}</EmptyContent>}
      </Empty>
    )
  }

  return (
    <div className="flex flex-col gap-4">
      <Tabs value={tab} onValueChange={(value: StatusTab) => setTab(value)}>
        <TabsList>
          {STATUS_TABS.map((value) => (
            <TabsTrigger key={value} value={value}>
              {TAB_LABELS[value]}
              <Badge variant="secondary" className="tabular-nums">
                {counts[value]}
              </Badge>
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      <div className="overflow-hidden rounded-lg border">
        <Table>
          <TableHeader className="bg-muted">
            {table.getHeaderGroups().map((headerGroup) => (
              <TableRow key={headerGroup.id}>
                {headerGroup.headers.map((header) => (
                  <TableHead key={header.id} colSpan={header.colSpan}>
                    {header.isPlaceholder ? null : (
                      <FlexRender header={header} />
                    )}
                  </TableHead>
                ))}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {visible.length === 0 ? (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="h-24 text-center text-muted-foreground"
                >
                  No wristbands with this status.
                </TableCell>
              </TableRow>
            ) : (
              table.getRowModel().rows.map((row) => (
                <TableRow key={row.id}>
                  {row.getAllCells().map((cell) => (
                    <TableCell key={cell.id}>
                      <FlexRender cell={cell} />
                    </TableCell>
                  ))}
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      </div>
    </div>
  )
}
