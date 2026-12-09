import { Link } from "@tanstack/react-router"
import { Card } from "@kemxtri/ui/components/card"
import { Skeleton } from "@kemxtri/ui/components/skeleton"

import type { DashboardOverview } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

const GUTTER = "px-4 lg:px-6"

type StatHref = "/projects" | "/exports"

/**
 * The three headline numbers as one flat strip atop the work block.
 * Cells with a destination link to the view behind the number.
 */
export function SectionCards({
  overview,
  onSelectWristbands,
}: {
  overview: DashboardOverview
  onSelectWristbands?: () => void
}) {
  const t = useT()
  const cards: Array<{
    title: string
    value: number
    footer: string
    to?: StatHref
    onSelect?: () => void
  }> = [
    {
      title: t("dashboard.projects"),
      value: overview.activeProjects,
      footer: t("dashboard.projectsNote"),
      to: "/projects",
    },
    {
      title: t("dashboard.wristbands"),
      value: overview.wristbandsInProgress,
      footer: t("dashboard.wristbandsNote"),
      onSelect: onSelectWristbands,
    },
    {
      title: t("dashboard.sheets"),
      value: overview.sheetsExportedLast30Days,
      footer: t("dashboard.sheetsNote"),
      to: "/exports",
    },
  ]

  return (
    <div className={GUTTER}>
      <Card className="@container/card overflow-hidden py-0">
        <div className="grid grid-cols-1 divide-y divide-border @3xl/main:grid-cols-3 @3xl/main:divide-x @3xl/main:divide-y-0">
          {cards.map((card) => {
            const body = (
              <>
                <span className="text-sm text-muted-foreground">
                  {card.title}
                </span>
                <span className="font-heading text-2xl font-semibold tabular-nums @[250px]/card:text-3xl">
                  {t.count(card.value)}
                </span>
                <span className="text-sm text-muted-foreground">
                  {card.footer}
                </span>
              </>
            )
            return card.to ? (
              <Link
                key={card.title}
                to={card.to}
                className="flex flex-col gap-1 px-4 py-4 transition-colors hover:bg-muted/50"
              >
                {body}
              </Link>
            ) : (
              <button
                key={card.title}
                type="button"
                onClick={card.onSelect}
                className="flex cursor-pointer flex-col gap-1 px-4 py-4 text-left transition-colors hover:bg-muted/50"
              >
                {body}
              </button>
            )
          })}
        </div>
      </Card>
    </div>
  )
}

/** Placeholder strip with the same shape while the overview loads. */
export function SectionCardsSkeleton() {
  return (
    <div className={GUTTER}>
      <Card className="@container/card overflow-hidden py-0">
        <div className="grid grid-cols-1 divide-y divide-border @3xl/main:grid-cols-3 @3xl/main:divide-x @3xl/main:divide-y-0">
          {[0, 1, 2].map((cell) => (
            <div key={cell} className="flex flex-col gap-3 px-4 py-4">
              <Skeleton className="h-4 w-24" />
              <Skeleton className="h-8 w-16" />
              <Skeleton className="h-4 w-40 max-w-full" />
            </div>
          ))}
        </div>
      </Card>
    </div>
  )
}
