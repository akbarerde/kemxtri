import { createFileRoute } from "@tanstack/react-router"
import { IconBuildingStore } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/suppliers")({
  component: () => (
    <SoonPage titleKey="nav.supplier" icon={<IconBuildingStore />} />
  ),
})
