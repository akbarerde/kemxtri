import { createFileRoute } from "@tanstack/react-router"
import { IconMessageCircle } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/chat")({
  component: () => (
    <SoonPage titleKey="nav.chat" icon={<IconMessageCircle />} />
  ),
})
