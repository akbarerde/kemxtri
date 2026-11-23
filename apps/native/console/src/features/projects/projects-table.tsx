import { Link } from "@tanstack/react-router"
import {
  FlexRender,
  createColumnHelper,
  tableFeatures,
  useTable,
} from "@tanstack/react-table"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { cn } from "@workspace/ui/lib/utils"

import type { ProjectDto } from "@/lib/ipc/bindings"
import { formatDate } from "@/lib/format"

const features = tableFeatures({})
const columnHelper = createColumnHelper<typeof features, ProjectDto>()

const columns = columnHelper.columns([
  columnHelper.accessor("name", {
    header: "Name",
    cell: ({ row }) => (
      <Link
        to="/projects/$projectId"
        params={{ projectId: row.original.id }}
        className="font-medium underline-offset-4 hover:underline"
      >
        {row.original.name}
      </Link>
    ),
  }),
  columnHelper.accessor("description", {
    header: "Description",
    cell: ({ getValue }) => (
      <span className="block max-w-md truncate text-muted-foreground">
        {getValue() || "—"}
      </span>
    ),
  }),
  columnHelper.accessor("wristbandCount", {
    header: () => <span className="block text-right">Wristbands</span>,
    cell: ({ getValue }) => (
      <span className="block text-right tabular-nums">{getValue()}</span>
    ),
  }),
  columnHelper.accessor("updatedAtMs", {
    header: "Updated",
    cell: ({ getValue }) => (
      <span className="tabular-nums">{formatDate(getValue())}</span>
    ),
  }),
])

/** Every project with its wristband count. */
export function ProjectsTable({ rows }: { rows: Array<ProjectDto> }) {
  const table = useTable({
    features,
    data: rows,
    columns,
    getRowId: (row) => row.id,
  })

  return (
    <div className="overflow-hidden rounded-lg border">
      <Table>
        <TableHeader className="bg-muted">
          {table.getHeaderGroups().map((headerGroup) => (
            <TableRow key={headerGroup.id}>
              {headerGroup.headers.map((header) => (
                <TableHead key={header.id} colSpan={header.colSpan}>
                  {header.isPlaceholder ? null : <FlexRender header={header} />}
                </TableHead>
              ))}
            </TableRow>
          ))}
        </TableHeader>
        <TableBody>
          {table.getRowModel().rows.map((row) => (
            <TableRow key={row.id}>
              {row.getAllCells().map((cell) => (
                <TableCell
                  key={cell.id}
                  className={cn(cell.column.id === "name" && "w-1/3")}
                >
                  <FlexRender cell={cell} />
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}
