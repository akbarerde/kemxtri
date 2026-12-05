// Draft for the user's review, including the refund wording.
import { createFileRoute } from "@tanstack/react-router"
import { LegalPage } from "@/components/legal-page"

export const Route = createFileRoute("/_site/terms")({ component: Terms })

function Terms() {
  return (
    <LegalPage
      title="site.terms"
      sections={[
        ["terms.order.title", "terms.order.body"],
        ["terms.pay.title", "terms.pay.body"],
        ["terms.refund.title", "terms.refund.body"],
      ]}
    />
  )
}
