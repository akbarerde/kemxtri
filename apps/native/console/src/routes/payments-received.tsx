import { Outlet, createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/payments-received")({
  component: Outlet,
})
