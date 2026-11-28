import { createFileRoute } from "@tanstack/react-router"
import { IconPackageImport } from "@tabler/icons-react"

import { SoonPage } from "@/components/soon-page"

export const Route = createFileRoute("/goods-receipts")({
  component: () => (
    <SoonPage titleKey="nav.goodsReceipt" icon={<IconPackageImport />} />
  ),
})
