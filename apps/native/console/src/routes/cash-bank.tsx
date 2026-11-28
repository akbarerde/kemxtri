import { createFileRoute } from "@tanstack/react-router"
import { IconBuildingBank } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/cash-bank")({
  component: () => (
    <SoonPage titleKey="nav.cashBank" icon={<IconBuildingBank />} />
  ),
})
