import { createFileRoute } from "@tanstack/react-router"
import { IconListTree } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/accounts")({
  component: () => <SoonPage titleKey="nav.account" icon={<IconListTree />} />,
})
