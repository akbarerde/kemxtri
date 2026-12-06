import type { ReactNode } from "react"
import { Badge } from "@kemxtri/ui/components/badge"
import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@kemxtri/ui/components/table"
import { useT } from "@/lib/i18n"
import type { Language, MessageKey } from "@/lib/i18n"
import { isOverdue } from "./queue"
import type {
  ReviewStatus,
  VerificationQueueSnapshot,
  VerificationRound,
} from "./queue"

const statuses = {
  SUBMITTED: "verification.submitted",
  UNDER_REVIEW: "verification.underReview",
  REVISION_REQUIRED: "verification.revisionRequired",
  APPROVED: "verification.approved",
  REJECTED: "verification.rejected",
} as const satisfies Record<ReviewStatus, MessageKey>

const dateFormat = {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: "Asia/Jakarta",
} as const
const wibFormats: Record<Language, Intl.DateTimeFormat> = {
  en: new Intl.DateTimeFormat("en-GB", dateFormat),
  id: new Intl.DateTimeFormat("id-ID", dateFormat),
}

export function WibTime({ value }: { value: string }) {
  const { language } = useT()
  return (
    <time dateTime={value}>
      {wibFormats[language].format(Date.parse(value))} WIB
    </time>
  )
}

export function VerificationQueue({
  snapshot,
  actions,
}: {
  snapshot: VerificationQueueSnapshot
  /** The staff actions for one round. A read-only preview passes none. */
  actions?: (round: VerificationRound) => ReactNode
}) {
  const t = useT()
  const { asOf, rounds } = snapshot
  const overdue = rounds.filter((round) => isOverdue(round, asOf)).length

  return (
    <section
      aria-label={t("verification.rounds")}
      className="flex min-w-0 flex-col gap-2"
    >
      <p role="status" className="text-sm text-muted-foreground">
        {t("verification.summary", { count: rounds.length, overdue })}
      </p>
      {rounds.length === 0 ? (
        <p className="rounded-md border p-4 text-sm">
          {t("verification.empty")}
        </p>
      ) : (
        <div
          role="region"
          aria-label={t("verification.table")}
          tabIndex={0}
          className="overflow-x-auto rounded-md border focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset [&>[data-slot=table-container]]:overflow-visible"
        >
          <Table className="min-w-lg">
            <TableCaption className="sr-only">
              {t("verification.table")}
            </TableCaption>
            <TableHeader>
              <TableRow>
                <TableHead scope="col">{t("verification.organizer")}</TableHead>
                <TableHead scope="col">{t("verification.round")}</TableHead>
                <TableHead scope="col">{t("verification.status")}</TableHead>
                <TableHead scope="col">{t("verification.received")}</TableHead>
                <TableHead scope="col">{t("verification.deadline")}</TableHead>
                <TableHead scope="col">{t("verification.reason")}</TableHead>
                {actions && (
                  <>
                    <TableHead scope="col">
                      {t("verification.reviewer")}
                    </TableHead>
                    <TableHead scope="col">
                      {t("verification.actions")}
                    </TableHead>
                  </>
                )}
              </TableRow>
            </TableHeader>
            <TableBody>
              {rounds.map((round) => (
                <TableRow key={`${round.applicationId}/${round.round}`}>
                  <TableHead scope="row" className="h-auto py-2">
                    <span className="block">
                      {round.applicant ?? round.organizerId}
                    </span>
                    <span className="block font-normal text-muted-foreground">
                      {round.applicationId}
                    </span>
                  </TableHead>
                  <TableCell className="tabular-nums">
                    {t.count(round.round)}
                  </TableCell>
                  <TableCell>
                    <div className="flex flex-wrap gap-1">
                      <Badge variant="outline">
                        {t(statuses[round.status])}
                      </Badge>
                      {isOverdue(round, asOf) && (
                        <Badge variant="destructive">
                          {t("verification.overdue")}
                        </Badge>
                      )}
                    </div>
                  </TableCell>
                  <TableCell className="tabular-nums">
                    <WibTime value={round.submittedAt} />
                    {round.receivedInService === false && (
                      <span className="block text-xs text-muted-foreground">
                        {t("verification.afterHours")}
                      </span>
                    )}
                  </TableCell>
                  <TableCell className="tabular-nums">
                    <WibTime value={round.reviewDueAt} />
                  </TableCell>
                  <TableCell className="whitespace-normal">
                    {round.reason ? (
                      <span lang={round.reason.language}>
                        {round.reason.text}
                      </span>
                    ) : (
                      t("verification.noReason")
                    )}
                  </TableCell>
                  {actions && (
                    <>
                      <TableCell>
                        {round.reviewer ?? t("verification.unassigned")}
                      </TableCell>
                      <TableCell>{actions(round)}</TableCell>
                    </>
                  )}
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      )}
    </section>
  )
}
