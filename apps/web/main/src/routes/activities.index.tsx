import { createFileRoute } from "@tanstack/react-router"
import { ActivityListPage } from "../activities"

export const Route = createFileRoute("/activities/")({
  component: ActivityListPage,
})
