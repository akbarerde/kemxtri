import { Outlet, createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/delivery-orders")({ component: Outlet })
