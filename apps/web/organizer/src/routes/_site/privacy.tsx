// Draft for the user's review.
import { createFileRoute } from "@tanstack/react-router"
import { LegalPage } from "@/components/legal-page"

export const Route = createFileRoute("/_site/privacy")({ component: Privacy })

function Privacy() {
  return (
    <LegalPage
      title="site.privacy"
      sections={[
        ["privacy.data.title", "privacy.data.body"],
        ["privacy.providers.title", "privacy.providers.body"],
        ["privacy.choices.title", "privacy.choices.body"],
      ]}
    />
  )
}
