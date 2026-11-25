import { createFileRoute } from "@tanstack/react-router"
import { IconUsers } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/customers")({
  component: () => <SoonPage title="Customer" icon={<IconUsers />} />,
})
