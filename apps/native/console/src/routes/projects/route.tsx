import { Outlet, createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/projects")({
  loader: () => ({ crumb: "Projects" }),
  component: Outlet,
})
