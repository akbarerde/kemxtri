import { createFileRoute } from "@tanstack/react-router"
import { useState } from "react"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { OnboardingApplication } from "@/components/onboarding-application"
import { useT } from "@/lib/i18n"
import {
  applicationScope,
  coreTransport,
  correctionOf,
  loadVerification,
  snapshotOf,
} from "@/lib/verification"
import type { VerificationForm } from "@/lib/verification"

export const Route = createFileRoute(
  "/_site/_account/applications/$organizerId"
)({
  loader: ({ params }) => loadVerification(params.organizerId),
  component: Application,
  errorComponent: Unavailable,
})

function Unavailable() {
  const t = useT()
  return (
    <Alert variant="destructive">
      <AlertDescription>{t("onboarding.loadFailed")}</AlertDescription>
    </Alert>
  )
}

function Application() {
  const form = Route.useLoaderData()
  // A different application starts with its own answers and its own version.
  return <Page key={form.applicationId} form={form} />
}

function Page({ form }: { form: VerificationForm }) {
  const t = useT()
  const { user } = Route.useRouteContext()
  const [transport] = useState(() => coreTransport(form))
  const snapshot = snapshotOf(form, user.id, user.email)
  if (!snapshot) {
    return (
      <section className="flex max-w-2xl flex-col gap-3">
        <h1 className="font-heading text-4xl font-semibold">
          {t("onboarding.title", {
            kind: t(
              form.kind === "personal"
                ? "onboarding.personal"
                : "onboarding.organization"
            ),
          })}
        </h1>
        <p role="status">
          {t("onboarding.status")}: {t(`organizers.status.${form.status}`)}
        </p>
      </section>
    )
  }
  const correction = correctionOf(form)
  return (
    <div className="flex flex-col gap-4">
      {form.status === "revision_required" && (
        <Alert>
          <AlertDescription>
            {t("onboarding.revision")}
            {correction?.reason && (
              <>
                {" "}
                <strong>{t("onboarding.reason")}:</strong> {correction.reason}
              </>
            )}
          </AlertDescription>
        </Alert>
      )}
      <OnboardingApplication
        scope={applicationScope(form, user.id)}
        snapshot={snapshot}
        transport={transport}
      />
    </div>
  )
}
