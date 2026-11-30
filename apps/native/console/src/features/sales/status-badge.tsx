import { Badge } from "@workspace/ui/components/badge"

import { useT } from "@/lib/i18n"
import type { InvoicePaymentStatus, SalesStatus } from "@workspace/api-client"

import { statusLabel } from "./documents"

export function StatusBadge({
  status,
}: {
  status: SalesStatus | InvoicePaymentStatus
}) {
  const t = useT()
  const variant =
    status === "void" ||
    status === "rejected" ||
    status === "overdue" ||
    status === "cancelled"
      ? "destructive"
      : status === "draft" || status === "unpaid"
        ? "outline"
        : status === "paid" || status === "closed"
          ? "default"
          : "secondary"
  return <Badge variant={variant}>{statusLabel(t, status)}</Badge>
}
