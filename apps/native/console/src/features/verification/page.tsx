import { useId, useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { Button } from "@kemxtri/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kemxtri/ui/components/dialog"
import { Field, FieldGroup, FieldLabel } from "@kemxtri/ui/components/field"
import { Textarea } from "@kemxtri/ui/components/textarea"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import {
  VerificationRequestError,
  assignReviewer,
  decideRound,
  downloadProof,
  readQueue,
  readReviewers,
} from "./core-port"
import type { Reviewer } from "./core-port"
import { outcomes } from "./queue"
import type { Outcome, RoundProof, VerificationRound } from "./queue"
import { VerificationQueue } from "./queue-page"

const queueKey = ["organizer", "verification", "queue"] as const
const reviewersKey = ["organizer", "verification", "reviewers"] as const
const MAX_REASON = 1000

const outcomeLabels = {
  approved: "verification.approved",
  revision_required: "verification.revisionRequired",
  rejected: "verification.rejected",
} as const satisfies Record<Outcome, MessageKey>

const proofKinds: Record<string, MessageKey> = {
  identity: "verification.proofKind.identity",
  bank: "verification.proofKind.bank",
  tax: "verification.proofKind.tax",
  nib: "verification.proofKind.nib",
}

const selectClass =
  "min-h-10 rounded-md border border-input bg-background px-3 text-sm focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring"

export default function VerificationPage() {
  const t = useT()
  const queryClient = useQueryClient()
  const queue = useQuery({
    queryKey: queueKey,
    queryFn: readQueue,
    refetchInterval: 60_000,
    retry: false,
  })
  // Only a lead may list reviewers, so a refusal here means the assign control is hidden.
  const reviewers = useQuery({
    queryKey: reviewersKey,
    queryFn: readReviewers,
    retry: false,
  })
  const [reviewing, setReviewing] = useState<VerificationRound | null>(null)

  const refresh = () => queryClient.invalidateQueries({ queryKey: queueKey })

  // A failed refresh keeps the queue and the open dialog; only a first load can fail whole.
  if (queue.error && !queue.data) {
    const denied =
      queue.error instanceof VerificationRequestError &&
      queue.error.status === 403
    return (
      <div className="p-4 lg:p-6">
        <p role="alert" className="rounded-md border p-4 text-sm">
          {t(denied ? "verification.noAccess" : "verification.loadFailed")}
        </p>
      </div>
    )
  }

  return (
    <div className="flex min-w-0 flex-col gap-5 p-4 lg:p-6">
      <header className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.organizerVerification")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("verification.serviceNote")}
        </p>
      </header>
      {queue.isRefetchError && (
        <p role="alert" className="rounded-md border p-3 text-sm">
          {t("verification.refreshFailed")}
        </p>
      )}
      {queue.data ? (
        <VerificationQueue
          snapshot={queue.data}
          actions={(round) => (
            <RoundActions
              round={round}
              reviewers={reviewers.data}
              onReview={() => setReviewing(round)}
              onAssigned={refresh}
            />
          )}
        />
      ) : (
        <p role="status" className="text-sm text-muted-foreground">
          {t("verification.loading")}
        </p>
      )}
      {reviewing && (
        <ReviewDialog
          round={reviewing}
          onClose={() => setReviewing(null)}
          onDecided={() => {
            setReviewing(null)
            void refresh()
          }}
        />
      )}
    </div>
  )
}

function RoundActions({
  round,
  reviewers,
  onReview,
  onAssigned,
}: {
  round: VerificationRound
  reviewers: Array<Reviewer> | undefined
  onReview: () => void
  onAssigned: () => void
}) {
  const t = useT()
  const selectId = useId()
  const [chosen, setChosen] = useState("")
  const assign = useMutation({
    mutationFn: () => assignReviewer(round.applicationId, round.round, chosen),
    onSuccess: () => {
      toast.success(t("verification.assigned"))
      onAssigned()
    },
    onError: () => toast.error(t("verification.assignFailed")),
  })
  const decided =
    round.status !== "SUBMITTED" && round.status !== "UNDER_REVIEW"

  return (
    <div className="flex flex-wrap items-end gap-2">
      {reviewers && !decided && (
        <>
          <select
            id={selectId}
            aria-label={t("verification.chooseReviewer", {
              round: round.round,
            })}
            className={selectClass}
            value={chosen}
            onChange={(event) => setChosen(event.target.value)}
          >
            <option value="">{t("verification.chooseReviewerEmpty")}</option>
            {reviewers.map((reviewer) => (
              <option key={reviewer.id} value={reviewer.id}>
                {reviewer.name}
              </option>
            ))}
          </select>
          <Button
            variant="outline"
            disabled={!chosen || assign.isPending}
            onClick={() => assign.mutate()}
          >
            {t("verification.assign")}
          </Button>
        </>
      )}
      {round.assignedToMe && !decided && (
        <Button onClick={onReview}>{t("verification.review")}</Button>
      )}
    </div>
  )
}

function ReviewDialog({
  round,
  onClose,
  onDecided,
}: {
  round: VerificationRound
  onClose: () => void
  onDecided: () => void
}) {
  const t = useT()
  const outcomeId = useId()
  const reasonId = useId()
  // No default: a reason alone must never approve an application by accident.
  const [outcome, setOutcome] = useState<Outcome | "">("")
  const [reason, setReason] = useState("")
  const decide = useMutation({
    mutationFn: () => {
      if (!outcome) throw new Error("A decision needs an outcome")
      return decideRound(
        round.applicationId,
        round.round,
        outcome,
        reason.trim()
      )
    },
    onSuccess: () => {
      toast.success(t("verification.decided"))
      onDecided()
    },
    onError: (error) =>
      toast.error(
        t(
          error instanceof VerificationRequestError && error.status === 409
            ? "verification.decisionConflict"
            : "verification.decideFailed"
        )
      ),
  })
  const proofs = useMutation({
    mutationFn: (proof: RoundProof) =>
      downloadProof(round.applicationId, proof),
    onError: () => toast.error(t("verification.proofFailed")),
  })

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {t("verification.reviewTitle", { round: round.round })}
          </DialogTitle>
          <DialogDescription>
            {round.applicant ?? round.organizerId}
          </DialogDescription>
        </DialogHeader>
        <section aria-label={t("verification.proofs")} className="grid gap-2">
          <h3 className="text-sm font-medium">{t("verification.proofs")}</h3>
          <ul className="grid gap-1">
            {(round.proofs ?? []).map((proof) => (
              <li key={proof.id}>
                <Button
                  variant="link"
                  className="h-auto p-0"
                  disabled={proofs.isPending}
                  onClick={() => proofs.mutate(proof)}
                >
                  {t("verification.downloadProof", {
                    kind: t(
                      proofKinds[proof.kind] ?? "verification.proofKind.other"
                    ),
                  })}
                </Button>
              </li>
            ))}
          </ul>
        </section>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor={outcomeId}>
              {t("verification.outcome")}
            </FieldLabel>
            <select
              id={outcomeId}
              className={selectClass}
              value={outcome}
              onChange={(event) =>
                setOutcome(event.target.value as Outcome | "")
              }
            >
              <option value="">{t("verification.outcomeEmpty")}</option>
              {outcomes.map((value) => (
                <option key={value} value={value}>
                  {t(outcomeLabels[value])}
                </option>
              ))}
            </select>
          </Field>
          <Field>
            <FieldLabel htmlFor={reasonId}>
              {t("verification.reasonLabel")}
            </FieldLabel>
            <Textarea
              id={reasonId}
              value={reason}
              maxLength={MAX_REASON}
              onChange={(event) => setReason(event.target.value)}
            />
          </Field>
        </FieldGroup>
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            {t("common.cancel")}
          </DialogClose>
          <Button
            disabled={!outcome || !reason.trim() || decide.isPending}
            onClick={() => decide.mutate()}
          >
            {t("verification.saveDecision")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
