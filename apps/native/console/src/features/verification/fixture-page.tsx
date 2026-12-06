import { useId, useState } from "react"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import {
  createFixtureQueuePort,
  fixtureCalendars,
  fixtureCheckpoints,
} from "./fixture-port"
import type { FixtureCalendar, FixtureCheckpoint } from "./fixture-port"
import { VerificationQueue, WibTime } from "./queue-page"

const calendarLabels = {
  "no-holidays": "verification.noHolidays",
  "collective-leave": "verification.collectiveLeave",
  "national-holiday": "verification.nationalHoliday",
} as const satisfies Record<FixtureCalendar, MessageKey>

const checkpointLabels = {
  "a-at-deadline-1": "verification.atDeadline",
  "a-past-deadline-1": "verification.pastDeadline",
  "a-revise-1": "verification.revisionRequired",
  "a-submit-2": "verification.resubmitted",
  "a-approve-2-retry": "verification.approved",
  "a-submit-initial-after-hours": "verification.initialAfterHours",
} as const satisfies Record<FixtureCheckpoint, MessageKey>

const selectClass =
  "min-h-10 rounded-md border border-input bg-background px-3 text-sm focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring"

export default function VerificationFixturePage() {
  const t = useT()
  const calendarId = useId()
  const checkpointId = useId()
  const [calendar, setCalendar] = useState<FixtureCalendar>("no-holidays")
  const [checkpoint, setCheckpoint] =
    useState<FixtureCheckpoint>("a-at-deadline-1")
  const snapshot = createFixtureQueuePort(calendar, checkpoint).read()

  return (
    <div className="flex min-w-0 flex-col gap-5 p-4 lg:p-6">
      <header className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.organizerVerification")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("verification.fixtureNotice")}
        </p>
      </header>

      <FieldGroup className="grid gap-3 sm:grid-cols-2">
        <Field>
          <FieldLabel htmlFor={calendarId}>
            {t("verification.calendar")}
          </FieldLabel>
          <select
            className={selectClass}
            id={calendarId}
            value={calendar}
            onChange={(event) =>
              setCalendar(event.target.value as FixtureCalendar)
            }
          >
            {fixtureCalendars.map((value) => (
              <option key={value} value={value}>
                {t(calendarLabels[value])}
              </option>
            ))}
          </select>
        </Field>
        <Field>
          <FieldLabel htmlFor={checkpointId}>
            {t("verification.checkpoint")}
          </FieldLabel>
          <select
            className={selectClass}
            id={checkpointId}
            value={checkpoint}
            onChange={(event) =>
              setCheckpoint(event.target.value as FixtureCheckpoint)
            }
          >
            {fixtureCheckpoints.map((value) => (
              <option key={value} value={value}>
                {t(checkpointLabels[value])}
              </option>
            ))}
          </select>
        </Field>
      </FieldGroup>

      <p className="text-sm text-muted-foreground">
        {t("verification.asOf")} <WibTime value={snapshot.asOf} />
      </p>
      <VerificationQueue snapshot={snapshot} />
    </div>
  )
}
