import { useQuery } from "@tanstack/react-query"
import { IconAlertTriangle, IconCircleCheck } from "@tabler/icons-react"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { preflightQuery } from "./queries"
import type { CanvasElement } from "./element"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"
import type { PreflightIssueDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

/** One issue as a sentence, with the first rows it affects. */
export function issueText(issue: PreflightIssueDto, t: T): string {
  const count = issue.count
  const what =
    issue.kind === "missingColumn"
      ? t("canvas.notInData", { column: issue.column })
      : t(`canvas.issue.${issue.kind}`, { count })
  if (issue.rows.length === 0) return what
  const more = count > issue.rows.length ? ", …" : ""
  const rows = `${issue.rows.map(t.count).join(", ")}${more}`
  return issue.rows.length === 1 && !more
    ? t("canvas.issue.withRow", { what, rows })
    : t("canvas.issue.withRows", { what, rows })
}

interface PreflightListProps {
  wristbandId: string
  elements: ReadonlyArray<CanvasElement>
  total: number
}

/** Problems the current canvas has with the data, over every row. */
export function PreflightList({
  wristbandId,
  elements,
  total,
}: PreflightListProps) {
  const check = useQuery(preflightQuery(wristbandId, elements))
  const t = useT()

  if (check.isPending) {
    return (
      <div role="status" className="flex flex-col gap-2">
        <p className="text-sm text-muted-foreground">
          {t("canvas.checking", { count: total })}
        </p>
        <Skeleton className="h-3 w-3/4" />
        <Skeleton className="h-3 w-1/2" />
      </div>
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
        {t("canvas.noProblems")}
      </p>
    )
  }

  const groups = new Map<number, Array<PreflightIssueDto>>()
  for (const issue of check.data) {
    groups.set(issue.element, [...(groups.get(issue.element) ?? []), issue])
  }
  return (
    <ul className="flex flex-col gap-3" aria-label={t("canvas.problems")}>
      {[...groups].map(([n, issues]) => {
        const el = elements[n - 1] as CanvasElement | undefined
        const kind = t(el?.kind.kind === "qr" ? "canvas.qrCode" : "canvas.text")
        return (
          <li key={n} className="flex flex-col gap-1">
            <p className="text-sm font-medium">
              {t("canvas.elementHeading", {
                n,
                kind,
                column: issues[0]?.column ?? "",
              })}
            </p>
            {issues.map((issue) => (
              <p
                key={issue.kind}
                className="flex items-start gap-1.5 text-sm text-muted-foreground tabular-nums"
              >
                <IconAlertTriangle className="mt-0.5 size-4 shrink-0 text-destructive" />
                {issueText(issue, t)}
              </p>
            ))}
          </li>
        )
      })}
    </ul>
  )
}
