import { Link } from "@tanstack/react-router"
import { IconArrowUpRight } from "@tabler/icons-react"
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"

import { useT } from "@/lib/i18n"
import type { SalesLinkDto } from "@workspace/api-client"

import { documentLink, documentTypes } from "./documents"
import { StatusBadge } from "./status-badge"

export function RelatedDocuments({
  related,
}: {
  related: Array<SalesLinkDto>
}) {
  const t = useT()
  if (related.length === 0) return null

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("sales.related")}</CardTitle>
      </CardHeader>
      <CardContent>
        <ul className="flex max-h-64 flex-col divide-y overflow-y-auto">
          {related.map((item) => (
            <li key={item.id}>
              <Link
                {...documentLink(item.kind, item.id)}
                className="flex items-center gap-2 rounded-sm px-1 py-2 hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset"
              >
                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="font-mono text-sm font-medium">
                    {item.number}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {t(documentTypes[item.kind].single)}
                  </span>
                </div>
                <StatusBadge status={item.status} />
                <IconArrowUpRight
                  aria-hidden
                  className="size-3.5 shrink-0 text-muted-foreground"
                />
              </Link>
            </li>
          ))}
        </ul>
      </CardContent>
    </Card>
  )
}
