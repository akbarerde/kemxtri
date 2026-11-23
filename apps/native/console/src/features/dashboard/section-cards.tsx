import {
  Card,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Skeleton } from "@workspace/ui/components/skeleton"

import { formatQuantity } from "@/features/projects/quantity"
import type { DashboardOverview } from "@/lib/ipc/bindings"

const GRID =
  "grid grid-cols-1 gap-4 px-4 *:data-[slot=card]:bg-linear-to-t *:data-[slot=card]:from-primary/5 *:data-[slot=card]:to-card *:data-[slot=card]:shadow-xs lg:px-6 @xl/main:grid-cols-2 @5xl/main:grid-cols-4 dark:*:data-[slot=card]:bg-card"

/** The four headline numbers, in the dashboard-01 card style. */
export function SectionCards({ overview }: { overview: DashboardOverview }) {
  const cards = [
    {
      title: "Active projects",
      value: overview.activeProjects,
      footer: "Projects with wristbands still to print",
    },
    {
      title: "Wristbands in progress",
      value: overview.wristbandsInProgress,
      footer: "Not yet exported",
    },
    {
      title: "Codes issued",
      value: overview.codesIssued,
      footer: "Unique QR codes generated",
    },
    {
      title: "Sheets exported",
      value: overview.sheetsExportedLast30Days,
      footer: "Last 30 days",
    },
  ]

  return (
    <div className={GRID}>
      {cards.map((card) => (
        <Card key={card.title} className="@container/card">
          <CardHeader>
            <CardDescription>{card.title}</CardDescription>
            <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
              {formatQuantity(card.value)}
            </CardTitle>
          </CardHeader>
          <CardFooter className="text-sm text-muted-foreground">
            {card.footer}
          </CardFooter>
        </Card>
      ))}
    </div>
  )
}

/** Placeholder cards with the same shape while the overview loads. */
export function SectionCardsSkeleton() {
  return (
    <div className={GRID}>
      {Array.from({ length: 4 }, (_, i) => (
        <Card key={i} className="@container/card">
          <CardHeader className="gap-3">
            <Skeleton className="h-4 w-32" />
            <Skeleton className="h-8 w-16" />
          </CardHeader>
          <CardFooter>
            <Skeleton className="h-4 w-48" />
          </CardFooter>
        </Card>
      ))}
    </div>
  )
}
