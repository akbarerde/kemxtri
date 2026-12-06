import { useEffect, useRef, useState } from "react"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { OnboardingForm, OnboardingSummary } from "@/components/onboarding-form"
import { useT } from "@/lib/i18n"
import {
  initialOnboardingDraft,
  persistOnboarding,
  sameOnboardingScope,
  validOnboardingSubmission,
} from "@/lib/onboarding-application"
import type {
  OnboardingScope,
  OnboardingSnapshot,
  OnboardingSubmission,
  OnboardingTransport,
} from "@/lib/onboarding-application"

type OnboardingApplicationProps = {
  scope: OnboardingScope
  snapshot: OnboardingSnapshot
  transport: OnboardingTransport
}

export function OnboardingApplication({
  scope,
  snapshot,
  transport,
}: OnboardingApplicationProps) {
  const t = useT()
  const validSnapshot =
    snapshot.status === "submitted"
      ? validOnboardingSubmission(snapshot)
      : Number.isSafeInteger(snapshot.maxAttachmentBytes) &&
        snapshot.maxAttachmentBytes > 0 &&
        (!snapshot.draft || snapshot.draft.kind === scope.kind)
  if (!sameOnboardingScope(scope, snapshot.scope) || !validSnapshot) {
    return (
      <Alert variant="destructive">
        <AlertDescription>{t("onboarding.unavailable")}</AlertDescription>
      </Alert>
    )
  }
  if (snapshot.status === "submitted")
    return <SubmittedApplication submission={snapshot} />

  return (
    <EditableApplication
      key={JSON.stringify([
        scope.userId,
        scope.organizerId,
        scope.applicationId,
        scope.kind,
      ])}
      snapshot={snapshot}
      transport={transport}
    />
  )
}

function EditableApplication({
  snapshot,
  transport,
}: {
  snapshot: Extract<OnboardingSnapshot, { status: "draft" }>
  transport: OnboardingTransport
}) {
  const t = useT()
  const { scope } = snapshot
  const [submission, setSubmission] = useState<OnboardingSubmission>()
  if (submission)
    return <SubmittedApplication submission={submission} focusHeading />

  return (
    <section className="flex max-w-2xl flex-col gap-6">
      <h1 className="font-heading text-4xl font-semibold">
        {t("onboarding.title", {
          kind: t(
            scope.kind === "PERSONAL"
              ? "onboarding.personal"
              : "onboarding.organization"
          ),
        })}
      </h1>
      <OnboardingForm
        applicationId={scope.applicationId}
        initialDraft={initialOnboardingDraft(snapshot)}
        maxAttachmentBytes={snapshot.maxAttachmentBytes}
        onPersist={async (applicationId, draft, files, intent) => {
          if (applicationId !== scope.applicationId)
            throw new Error("Organizer application scope changed")
          const result = await persistOnboarding(transport, {
            scope,
            draft,
            files,
            intent,
          })
          if (result.status === "draft") return result.attachments
          setSubmission(result)
          return draft.attachments
        }}
      />
    </section>
  )
}

function SubmittedApplication({
  submission,
  focusHeading,
}: {
  submission: OnboardingSubmission
  focusHeading?: boolean
}) {
  const t = useT()
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (focusHeading) heading.current?.focus()
  }, [focusHeading])
  const formatter = new Intl.DateTimeFormat(
    t.language === "id" ? "id-ID" : "en-GB",
    {
      dateStyle: "medium",
      timeStyle: "short",
      timeZone: "Asia/Jakarta",
    }
  )

  return (
    <section className="flex max-w-2xl flex-col gap-6">
      <h1
        ref={heading}
        tabIndex={-1}
        className="font-heading text-4xl font-semibold"
      >
        {t("onboarding.submitted")}
      </h1>
      <dl className="grid gap-x-4 gap-y-1 text-sm sm:grid-cols-[1fr_auto] sm:gap-y-2">
        <dt>{t("onboarding.submittedAt")}</dt>
        <dd>
          <time dateTime={submission.submittedAt}>
            {formatter.format(new Date(submission.submittedAt))} WIB
          </time>
        </dd>
        <dt>{t("onboarding.reviewDueAt")}</dt>
        <dd>
          <time dateTime={submission.reviewDueAt}>
            {formatter.format(new Date(submission.reviewDueAt))} WIB
          </time>
        </dd>
      </dl>
      {submission.applicationStatus && (
        <p className="text-sm" role="status">
          {t("onboarding.status")}:{" "}
          {t(`organizers.status.${submission.applicationStatus}`)}
        </p>
      )}
      {submission.decision && (
        <dl className="grid gap-x-4 gap-y-1 text-sm sm:grid-cols-[1fr_auto] sm:gap-y-2">
          <dt>{t("onboarding.decidedAt")}</dt>
          <dd>
            <time dateTime={submission.decision.decidedAt}>
              {formatter.format(new Date(submission.decision.decidedAt))} WIB
            </time>
          </dd>
          {submission.decision.reason && (
            <>
              <dt>{t("onboarding.reason")}</dt>
              <dd>{submission.decision.reason}</dd>
            </>
          )}
        </dl>
      )}
      <OnboardingSummary
        maskedTaxId={submission.maskedTaxId}
        maskedAccountNumber={submission.maskedAccountNumber}
      />
    </section>
  )
}
