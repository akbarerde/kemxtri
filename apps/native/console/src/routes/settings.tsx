import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import { AboutSection } from "@/features/settings/about-section"
import { CompanySection } from "@/features/settings/company-section"
import { GeneralSection } from "@/features/settings/general-section"
import { companyQuery } from "@/features/sales/print/company-query"
import { BackupsSection } from "@/features/settings/backups"
import { UsersSection } from "@/features/settings/users"
import { StudioLocksSection } from "@/features/settings/studio-locks"
import { useIsOwner } from "@/lib/role"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

export const Route = createFileRoute("/settings")({
  loader: ({ context }) => {
    void context.queryClient.prefetchQuery(companyQuery)
  },
  component: SettingsPage,
})

const SECTIONS: ReadonlyArray<{ id: string; labelKey: MessageKey }> = [
  { id: "general", labelKey: "settings.general.title" },
  { id: "company", labelKey: "sales.company.title" },
  { id: "users", labelKey: "users.title" },
  { id: "studio-locks", labelKey: "studioLocks.title" },
  { id: "backups", labelKey: "backups.title" },
  { id: "about", labelKey: "settings.about.title" },
]

function SettingsPage() {
  const t = useT()
  const isOwner = useIsOwner()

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
          items={SECTIONS.filter(
            ({ id }) =>
              (id !== "users" && id !== "studio-locks" && id !== "backups") ||
              isOwner
          ).map(({ id, labelKey }) => ({
            id,
            label: t(labelKey),
          }))}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <GeneralSection />
          <CompanySection />
          {isOwner && <UsersSection />}
          {isOwner && <StudioLocksSection />}
          {isOwner && <BackupsSection />}
          <AboutSection />
        </div>
      </div>
    </div>
  )
}
