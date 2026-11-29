import { createFileRoute } from "@tanstack/react-router"
import { PortalPricesPage } from "@/features/portal/prices-page"

export const Route = createFileRoute("/portal-prices")({
  component: PortalPricesPage,
})
