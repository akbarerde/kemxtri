import { StatCards, StatCardsSkeleton } from "@/components/stat-cards"
import type { DashboardOverview } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

const GUTTER = "px-4 lg:px-6"

/** The three headline numbers, in the dashboard-01 card style. */
export function SectionCards({ overview }: { overview: DashboardOverview }) {
  const t = useT()

  return (
    <StatCards
      className={GUTTER}
      cards={[
        {
          title: t("dashboard.projects"),
          value: overview.activeProjects,
          footer: t("dashboard.projectsNote"),
        },
        {
          title: t("dashboard.wristbands"),
          value: overview.wristbandsInProgress,
          footer: t("dashboard.wristbandsNote"),
        },
        {
          title: t("dashboard.sheets"),
          value: overview.sheetsExportedLast30Days,
          footer: t("dashboard.sheetsNote"),
        },
      ]}
    />
  )
}

/** Placeholder cards with the same shape while the overview loads. */
export function SectionCardsSkeleton() {
  return <StatCardsSkeleton className={GUTTER} />
}
