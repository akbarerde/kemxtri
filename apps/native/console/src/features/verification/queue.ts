export const reviewStatuses = [
  "SUBMITTED",
  "UNDER_REVIEW",
  "REVISION_REQUIRED",
  "APPROVED",
  "REJECTED",
] as const

export type ReviewStatus = (typeof reviewStatuses)[number]

export interface RoundProof {
  id: string
  kind: string
  mediaType: string
  sizeBytes: number
}

export interface VerificationRound {
  applicationId: string
  organizerId: string
  round: number
  status: ReviewStatus
  submittedAt: string
  reviewDueAt: string
  reason?: { text: string; language?: string }
  /** From Core. A fixture round has none of these. */
  applicant?: string
  reviewer?: string
  assignedToMe?: boolean
  overdue?: boolean
  receivedInService?: boolean
  proofs?: ReadonlyArray<RoundProof>
}

export interface VerificationQueueSnapshot {
  asOf: string
  rounds: ReadonlyArray<VerificationRound>
}

export interface VerificationQueuePort {
  read: () => VerificationQueueSnapshot
}

/** A round Core already judged overdue stays so; a fixture round is judged here. */
export function isOverdue(round: VerificationRound, asOf: string): boolean {
  return (
    round.overdue ??
    ((round.status === "SUBMITTED" || round.status === "UNDER_REVIEW") &&
      Date.parse(asOf) > Date.parse(round.reviewDueAt))
  )
}

export const outcomes = ["approved", "revision_required", "rejected"] as const
export type Outcome = (typeof outcomes)[number]

/** One round as Core sends it from `GET /api/v1/organizer-verification/queue`. */
export interface CoreRound {
  applicationId: string
  organizerId: string
  applicant: string
  round: number
  /** `awaiting_assignment` and `in_review` are open, `decided` has an outcome. */
  state: string
  outcome: string | null
  submittedAt: string
  reviewDueAt: string
  overdue: boolean
  receivedInService: boolean
  reviewer: string | null
  assignedToMe: boolean
  reason: string | null
  proofs: ReadonlyArray<RoundProof>
}

export interface CoreQueue {
  asOf: number
  rounds: ReadonlyArray<CoreRound>
}

/** A round's own status: its state, and once decided its outcome, never the application's. */
function roundStatus(round: CoreRound): ReviewStatus {
  if (round.state === "decided") {
    if (round.outcome === "approved") return "APPROVED"
    if (round.outcome === "revision_required") return "REVISION_REQUIRED"
    if (round.outcome === "rejected") return "REJECTED"
  }
  return round.state === "in_review" ? "UNDER_REVIEW" : "SUBMITTED"
}

export function fromCore(queue: CoreQueue): VerificationQueueSnapshot {
  return {
    asOf: new Date(queue.asOf).toISOString(),
    rounds: queue.rounds.map((round) => ({
      applicationId: round.applicationId,
      organizerId: round.organizerId,
      round: round.round,
      status: roundStatus(round),
      submittedAt: round.submittedAt,
      reviewDueAt: round.reviewDueAt,
      reason: round.reason ? { text: round.reason } : undefined,
      applicant: round.applicant,
      reviewer: round.reviewer ?? undefined,
      assignedToMe: round.assignedToMe,
      overdue: round.overdue,
      receivedInService: round.receivedInService,
      proofs: round.proofs,
    })),
  }
}
