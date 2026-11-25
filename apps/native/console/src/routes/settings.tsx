import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import { AboutSection } from "@/features/settings/about-section"
import { DataSection } from "@/features/settings/data-section"
import { GeneralSection } from "@/features/settings/general-section"
import { backupInfoQuery } from "@/features/settings/queries"

export const Route = createFileRoute("/settings")({
  loader: ({ context }) => context.queryClient.ensureQueryData(backupInfoQuery),
  component: SettingsPage,
})

const SECTIONS = [
  { id: "general", label: "General" },
  { id: "data", label: "Data & backups" },
  { id: "about", label: "About" },
]

function SettingsPage() {
  return (
    <div className="flex flex-1 flex-col gap-8 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Settings
        </h1>
        <p className="text-sm text-muted-foreground">
          Language and theme, where the data lives, its backups, and this
          version.
        </p>
      </div>
      <div className="grid w-full max-w-5xl gap-8 lg:grid-cols-[12rem_minmax(0,1fr)]">
        <SectionNav
          title="Settings"
          items={SECTIONS}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <GeneralSection />
          <DataSection />
          <AboutSection />
        </div>
      </div>
    </div>
  )
}
