import type { ReactNode } from "react"
import { IconArrowLeft } from "@tabler/icons-react"
import { Link } from "@tanstack/react-router"

import { useT } from "@/lib/i18n"
import type { SalesSummaryDto_Serialize as SalesSummaryDto } from "@/lib/ipc/bindings"

import { documentTypes } from "./documents"
import { StatusBadge } from "./status-badge"

export function DocumentHeader({
  summary,
  children,
}: {
  summary: SalesSummaryDto
  children: ReactNode
}) {
  const t = useT()
  const { kind, number, status, paymentStatus } = summary
  const type = documentTypes[kind]

  return (
    <header className="flex flex-col gap-2">
      <Link
        to={type.route}
        className="flex w-fit items-center gap-1.5 rounded-xs text-sm text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
      >
        <IconArrowLeft aria-hidden className="size-4" />
        {t(type.title)}
      </Link>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <h1 className="font-mono text-2xl font-semibold tracking-tight">
            {number}
          </h1>
          <StatusBadge status={status} />
          {paymentStatus && <StatusBadge status={paymentStatus} />}
        </div>
        <div className="flex flex-wrap items-center gap-2">{children}</div>
      </div>
    </header>
  )
}
