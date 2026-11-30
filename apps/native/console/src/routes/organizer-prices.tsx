import { createFileRoute } from "@tanstack/react-router"
import { OrganizerPricesPage } from "@/features/organizer/prices-page"

export const Route = createFileRoute("/organizer-prices")({
  component: OrganizerPricesPage,
})
