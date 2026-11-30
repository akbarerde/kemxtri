import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import { AboutSection } from "@/features/settings/about-section"
import { CompanySection } from "@/features/settings/company-section"
import { DataSection } from "@/features/settings/data-section"
import { GeneralSection } from "@/features/settings/general-section"
import { OrganizerSection } from "@/features/organizer/settings-section"
import { companyQuery } from "@/features/sales/print/company-query"
import { backupInfoQuery } from "@/features/settings/queries"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

export const Route = createFileRoute("/settings")({
  loader: ({ context }) => {
    // Company loads on its own: its failure must not block Data (restore).
    void context.queryClient.prefetchQuery(companyQuery)
    return context.queryClient.ensureQueryData(backupInfoQuery)
  },
  component: SettingsPage,
})

const SECTIONS: ReadonlyArray<{ id: string; labelKey: MessageKey }> = [
  { id: "general", labelKey: "settings.general.title" },
  { id: "company", labelKey: "sales.company.title" },
  { id: "organizer", labelKey: "organizer.title" },
  { id: "data", labelKey: "settings.data.title" },
  { id: "about", labelKey: "settings.about.title" },
]

function SettingsPage() {
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-8 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.settings")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("settings.description")}
        </p>
      </div>
      <div className="grid w-full max-w-5xl gap-8 lg:grid-cols-[12rem_minmax(0,1fr)]">
        <SectionNav
          title={t("nav.settings")}
          items={SECTIONS.map(({ id, labelKey }) => ({
            id,
            label: t(labelKey),
          }))}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <GeneralSection />
          <CompanySection />
          <OrganizerSection />
          <DataSection />
          <AboutSection />
        </div>
      </div>
    </div>
  )
}
