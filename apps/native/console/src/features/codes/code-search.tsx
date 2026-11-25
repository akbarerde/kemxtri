import { useDeferredValue, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { IconSearch } from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import { MIN_SEARCH, codeSearchQuery } from "./queries"
import type { CodeMatchDto, CodeSourceDto } from "@/lib/ipc/bindings"
import { formatCount, formatDateTime } from "@/lib/format"
import { commandErrorMessage } from "@/lib/ipc/errors"

const SOURCE_LABEL: Record<CodeSourceDto, string> = {
  generated: "Generated",
  imported: "Imported",
  manual: "Manual",
}

function Deleted() {
  return <span className="text-muted-foreground italic">Deleted</span>
}

/** Where the code is: its project and wristband, linked while they exist. */
function Owner({ code }: { code: CodeMatchDto }) {
  return (
    <>
      <TableCell>
        {code.projectName ? (
          <Link
            to="/projects/$projectId"
            params={{ projectId: code.projectId }}
            className="underline-offset-4 hover:underline"
          >
            {code.projectName}
          </Link>
        ) : (
          <Deleted />
        )}
      </TableCell>
      <TableCell>
        {code.wristbandName && code.projectName ? (
          <Link
            to="/projects/$projectId/wristbands/$wristbandId/data"
            params={{
              projectId: code.projectId,
              wristbandId: code.wristbandId,
            }}
            className="font-medium underline-offset-4 hover:underline"
          >
            {code.wristbandName}
          </Link>
        ) : (
          <Deleted />
        )}
      </TableCell>
    </>
  )
}

/** A search box over every UID issued on this PC, with the matches. */
export function CodeSearch() {
  const [text, setText] = useState("")
  const query = useDeferredValue(text.trim())
  const search = useQuery(codeSearchQuery(query))
  const short = query.length < MIN_SEARCH

  return (
    <div className="flex flex-col gap-4">
      <InputGroup className="h-9 w-full max-w-md">
        <InputGroupAddon>
          <IconSearch />
        </InputGroupAddon>
        <InputGroupInput
          aria-label="Search codes"
          placeholder="Search a code, for example VIP-1E7B…"
          autoComplete="off"
          spellCheck={false}
          className="font-mono"
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        {search.isFetching && (
          <InputGroupAddon align="inline-end">
            <Spinner />
          </InputGroupAddon>
        )}
      </InputGroup>

      {short ? (
        <p className="text-sm text-muted-foreground">
          Type at least {MIN_SEARCH} characters of a code.
        </p>
      ) : search.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(search.error)}
        </p>
      ) : search.data && search.data.matches.length === 0 ? (
        <p className="text-sm text-muted-foreground" data-slot="no-codes">
          No issued code contains “{query.toUpperCase()}”.
        </p>
      ) : search.data ? (
        <div className="flex flex-col gap-2">
          <div className="overflow-hidden rounded-lg border">
            <Table>
              <TableHeader className="bg-muted">
                <TableRow>
                  <TableHead>Code</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead>Project</TableHead>
                  <TableHead>Wristband</TableHead>
                  <TableHead className="text-right">Row</TableHead>
                  <TableHead>Source</TableHead>
                  <TableHead>Issued</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {search.data.matches.map((code) => (
                  <TableRow
                    key={`${code.code}-${code.wristbandId}`}
                    data-slot="code-row"
                  >
                    <TableCell className="font-mono font-medium">
                      {code.code}
                    </TableCell>
                    <TableCell>
                      {code.status === "active" ? (
                        <Badge variant="outline" className="px-1.5">
                          Active
                        </Badge>
                      ) : (
                        <Badge
                          variant="outline"
                          className="px-1.5 text-muted-foreground"
                          title={
                            code.retiredAtMs
                              ? `Retired ${formatDateTime(code.retiredAtMs)}`
                              : undefined
                          }
                        >
                          Retired
                        </Badge>
                      )}
                    </TableCell>
                    <Owner code={code} />
                    <TableCell className="text-right tabular-nums">
                      {code.row ? formatCount(code.row) : "—"}
                    </TableCell>
                    <TableCell className="text-muted-foreground">
                      {SOURCE_LABEL[code.source]}
                    </TableCell>
                    <TableCell className="whitespace-nowrap tabular-nums">
                      {formatDateTime(code.issuedAtMs)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
          {search.data.more && (
            <p className="text-sm text-muted-foreground">
              Showing the first {search.data.matches.length}. Type more of the
              code.
            </p>
          )}
        </div>
      ) : null}
    </div>
  )
}
