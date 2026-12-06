export const reviewStatuses = [
  "SUBMITTED",
  "UNDER_REVIEW",
  "REVISION_REQUIRED",
  "APPROVED",
  "REJECTED",
] as const

export type ReviewStatus = (typeof reviewStatuses)[number]

export interface VerificationRound {
  applicationId: string
  organizerId: string
  round: number
  status: ReviewStatus
  submittedAt: string
  reviewDueAt: string
  reason?: { text: string; language?: string }
}

export interface VerificationQueueSnapshot {
  asOf: string
  rounds: ReadonlyArray<VerificationRound>
}

export interface VerificationQueuePort {
  read: () => VerificationQueueSnapshot
}

export function isOverdue(round: VerificationRound, asOf: string): boolean {
  return (
    (round.status === "SUBMITTED" || round.status === "UNDER_REVIEW") &&
    Date.parse(asOf) > Date.parse(round.reviewDueAt)
  )
}
