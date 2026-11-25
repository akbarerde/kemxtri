import { createFileRoute } from "@tanstack/react-router"
import { IconFileInvoice } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/invoices")({
  component: () => <SoonPage title="Invoice" icon={<IconFileInvoice />} />,
})
