import { createFileRoute, notFound } from "@tanstack/react-router"
import { NotFound } from "@/components/not-found"

export const Route = createFileRoute("/_site/$")({
  loader: () => {
    throw notFound()
  },
  notFoundComponent: NotFound,
})
