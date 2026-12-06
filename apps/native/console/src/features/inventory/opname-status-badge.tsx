import { Badge } from "@kemxtri/ui/components/badge"

import { useT } from "@/lib/i18n"
import type { OpnameStatus } from "@kemxtri/api-client"

/** Draft or Posted. */
export function OpnameStatusBadge({ status }: { status: OpnameStatus }) {
  const t = useT()
  return status === "posted" ? (
    <Badge variant="secondary">{t("opname.posted")}</Badge>
  ) : (
    <Badge variant="outline">{t("opname.draft")}</Badge>
  )
}
