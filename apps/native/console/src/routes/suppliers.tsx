import { createFileRoute } from "@tanstack/react-router"

import { PartnersPage } from "@/features/partners/partners-page"
import { partnersQuery } from "@/features/partners/queries"

export const Route = createFileRoute("/suppliers")({
  loader: ({ context }) =>
    context.queryClient.ensureQueryData(partnersQuery("supplier")),
  component: () => <PartnersPage kind="supplier" />,
})
