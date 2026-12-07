import { createFileRoute } from "@tanstack/react-router"
import { Alert, AlertDescription } from "@kemxtri/ui/components/alert"
import { ActivityEditor } from "@/components/activity-editor"
import { getActivity } from "@/lib/activities"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute(
  "/_site/_account/activities/$organizerId/$activityId"
)({
  loader: ({ params }) => getActivity(params.organizerId, params.activityId),
  component: Activity,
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

function Activity() {
  const { organizerId } = Route.useParams()
  const detail = Route.useLoaderData()
  // Another Activity starts from its own stored state and revision.
  return (
    <ActivityEditor
      key={detail.id}
      organizerId={organizerId}
      initial={detail}
    />
  )
}
