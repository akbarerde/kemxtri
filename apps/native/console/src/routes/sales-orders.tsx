import { Outlet, createFileRoute } from "@tanstack/react-router"

export const Route = createFileRoute("/sales-orders")({ component: Outlet })
