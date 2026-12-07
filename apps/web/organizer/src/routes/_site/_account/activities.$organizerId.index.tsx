import { createFileRoute } from "@tanstack/react-router"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { ActivitiesPage } from "@/components/activities-page"
import { listActivities } from "@/lib/activities"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute(
  "/_site/_account/activities/$organizerId/"
)({
  loader: async ({ params }) => ({
    activities: await listActivities(params.organizerId),
  }),
  component: Activities,
  errorComponent: Unavailable,
})

function Unavailable() {
  const t = useT()
  return (
    <Alert variant="destructive">
      <AlertDescription>{t("activities.noAccess")}</AlertDescription>
    </Alert>
  )
}

function Activities() {
  const { organizerId } = Route.useParams()
  const { activities } = Route.useLoaderData()
  return <ActivitiesPage organizerId={organizerId} activities={activities} />
}
