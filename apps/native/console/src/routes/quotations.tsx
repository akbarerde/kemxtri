import { createFileRoute } from "@tanstack/react-router"
import { IconFileDollar } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/quotations")({
  component: () => <SoonPage title="Quotation" icon={<IconFileDollar />} />,
})
