import { createFileRoute } from "@tanstack/react-router"
import { IconBook } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/journal")({
  component: () => <SoonPage titleKey="nav.journal" icon={<IconBook />} />,
})
