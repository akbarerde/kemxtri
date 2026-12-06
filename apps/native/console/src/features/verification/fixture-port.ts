import fixture from "../../../../../../docs/fixtures/f02-03-verification-queue.json"
import { reviewStatuses } from "./queue"
import type { VerificationQueuePort, VerificationRound } from "./queue"

export type FixtureCalendar = keyof typeof fixture.calendars

export const fixtureCalendars = Object.keys(
  fixture.calendars
) as Array<FixtureCalendar>

export const fixtureCheckpoints = [
  "a-at-deadline-1",
  "a-past-deadline-1",
  "a-revise-1",
  "a-submit-2",
  "a-approve-2-retry",
  "a-submit-initial-after-hours",
] as const

export type FixtureCheckpoint = (typeof fixtureCheckpoints)[number]

type FixtureStep =
  (typeof fixture.steps)[number] | typeof fixture.afterHoursInitialSubmission

function projectRound(
  step: FixtureStep,
  calendar: FixtureCalendar,
  rounds: Map<string, VerificationRound>
) {
  if (!("submission" in step) || typeof step.submission !== "string") return
  const { submission, expect } = step
  if (
    typeof expect.round !== "number" ||
    ("allowed" in expect && expect.allowed === false)
  )
    return
  const status = reviewStatuses.find((value) => value === expect.status)
  const organizerId = Object.entries(fixture.submissions).find(
    ([id]) => id === submission
  )?.[1].organizer
  if (!status || !organizerId) return

  const key = `${submission}/${expect.round}`
  const previous = rounds.get(key)
  const submittedAt =
    previous?.submittedAt ??
    (step.action === "submit_complete" ? step.at : undefined)
  const reviewDueAt =
    ("dueAtByCalendar" in expect && expect.dueAtByCalendar?.[calendar]) ||
    ("dueAt" in expect && expect.dueAt) ||
    previous?.reviewDueAt
  if (!submittedAt || !reviewDueAt) return

  rounds.set(key, {
    applicationId: submission,
    organizerId,
    round: expect.round,
    status,
    submittedAt,
    reviewDueAt,
    reason:
      "reason" in step && step.reason
        ? { text: step.reason, language: "id" }
        : previous?.reason,
  })
}

export function createFixtureQueuePort(
  calendar: FixtureCalendar,
  checkpoint: FixtureCheckpoint
): VerificationQueuePort {
  const steps: ReadonlyArray<FixtureStep> =
    checkpoint === fixture.afterHoursInitialSubmission.id
      ? [fixture.afterHoursInitialSubmission]
      : fixture.steps

  return {
    read() {
      const rounds = new Map<string, VerificationRound>()
      for (const step of steps) {
        projectRound(step, calendar, rounds)
        if (step.id === checkpoint && step.at) {
          return { asOf: step.at, rounds: [...rounds.values()].reverse() }
        }
      }
      throw new Error(`Missing verification fixture checkpoint ${checkpoint}`)
    },
  }
}
