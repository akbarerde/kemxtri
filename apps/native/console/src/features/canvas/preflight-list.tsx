import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle, IconCircleCheck } from "@tabler/icons-react"
import { Spinner } from "@workspace/ui/components/spinner"

import { preflightQuery } from "./queries"
import type { CanvasElement } from "./element"
import { formatCount } from "@/lib/format"
import type { PreflightIssueDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

/** One issue as a sentence, with the first rows it affects. */
export function issueText(issue: PreflightIssueDto): string {
  const k = issue.count
  const one = k === 1
  const n = formatCount(k)
  const what = {
    missingColumn: `“${issue.column}” is not in the data.`,
    empty: one ? "1 empty value" : `${n} empty values`,
    unsupportedCharacter: one
      ? "1 value has characters the font can't print"
      : `${n} values have characters the font can't print`,
    tooWide: one
      ? "1 value is wider than the box"
      : `${n} values are wider than the box`,
    qrTooDense: one
      ? "1 value doesn't fit a QR code of this size"
      : `${n} values don't fit a QR code of this size`,
  }[issue.kind]
  if (issue.rows.length === 0) return what
  const more = k > issue.rows.length ? ", …" : ""
  const label = issue.rows.length === 1 && !more ? "row" : "rows"
  return `${what} (${label} ${issue.rows.map(formatCount).join(", ")}${more})`
}

interface PreflightListProps {
  wristbandId: string
  /** The saved layout's elements, for the headings. */
  elements: ReadonlyArray<CanvasElement>
  total: number
  /** The saved layout's time: a new save checks again. */
  savedAtMs: number
}

/** Problems the saved layout has with the data, over every row. */
export function PreflightList({
  wristbandId,
  elements,
  total,
  savedAtMs,
}: PreflightListProps) {
  const check = useQuery(preflightQuery(wristbandId, savedAtMs))

  if (check.isPending) {
    return (
      <p className="flex items-center gap-2 text-sm text-muted-foreground">
        <Spinner /> Checking {formatCount(total)} {total === 1 ? "row" : "rows"}
        …
      </p>
    )
  }
  if (check.isError) {
    return (
      <p className="text-sm text-destructive" role="alert">
        {commandErrorMessage(check.error)}
      </p>
    )
  }
  if (check.data.length === 0) {
    return (
      <p className="flex items-center gap-2 text-sm text-muted-foreground">
        <IconCircleCheck className="size-4 text-primary" />
        No problems found.
      </p>
    )
  }

  const groups = new Map<number, Array<PreflightIssueDto>>()
  for (const issue of check.data) {
    groups.set(issue.element, [...(groups.get(issue.element) ?? []), issue])
  }
  return (
    <ul className="flex flex-col gap-3" aria-label="Problems">
      {[...groups].map(([n, issues]) => {
        const el = elements[n - 1] as CanvasElement | undefined
        const kind = el?.kind.kind === "qr" ? "QR Code" : "Text"
        return (
          <li key={n} className="flex flex-col gap-1">
            <p className="text-sm font-medium">
              Element {n} · {kind} · {issues[0]?.column}
            </p>
            {issues.map((issue) => (
              <p
                key={issue.kind}
                className="flex items-start gap-1.5 text-sm text-muted-foreground tabular-nums"
              >
                <IconAlertTriangle className="mt-0.5 size-4 shrink-0 text-destructive" />
                {issueText(issue)}
              </p>
            ))}
          </li>
        )
      })}
    </ul>
  )
}
