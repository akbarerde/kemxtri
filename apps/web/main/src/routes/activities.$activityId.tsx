import { createFileRoute } from "@tanstack/react-router"
import { ActivityDetailPage } from "../activities"

export const Route = createFileRoute("/activities/$activityId")({
  component: Detail,
})

function Detail() {
  const { activityId } = Route.useParams()
  return <ActivityDetailPage id={activityId} />
}
