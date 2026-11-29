import {
  Card,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Skeleton } from "@workspace/ui/components/skeleton"
import { cn } from "@workspace/ui/lib/utils"

import { useT } from "@/lib/i18n"

/** One, two or three columns by the width of the nearest `@container/main`. */
const GRID =
  "grid grid-cols-1 gap-4 *:data-[slot=card]:bg-linear-to-t *:data-[slot=card]:from-primary/5 *:data-[slot=card]:to-card *:data-[slot=card]:shadow-xs @xl/main:grid-cols-2 @5xl/main:grid-cols-3 dark:*:data-[slot=card]:bg-card"

export interface StatCard {
  title: string
  /** A count, or an already formatted value (money). */
  value: number | string
  footer: string
}

/** Headline numbers in the dashboard-01 card style. */
export function StatCards({
  cards,
  className,
}: {
  cards: ReadonlyArray<StatCard>
  className?: string
}) {
  const t = useT()

  return (
    <div className={cn(GRID, className)}>
      {cards.map((card) => (
        <Card key={card.title} className="@container/card">
          <CardHeader>
            <CardDescription>{card.title}</CardDescription>
            <CardTitle className="text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
              {typeof card.value === "string"
                ? card.value
                : t.count(card.value)}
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

/** Placeholder cards with the same shape while the numbers load. */
export function StatCardsSkeleton({
  count = 3,
  className,
}: {
  count?: number
  className?: string
}) {
  return (
    <div className={cn(GRID, className)}>
      {Array.from({ length: count }, (_, i) => (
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
