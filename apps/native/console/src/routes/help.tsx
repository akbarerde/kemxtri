import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import {
  SettingRow,
  SettingsSection,
} from "@/features/settings/settings-section"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

export const Route = createFileRoute("/help")({
  component: HelpPage,
})

const SECTIONS: ReadonlyArray<{ id: string; labelKey: MessageKey }> = [
  { id: "team", labelKey: "help.team.title" },
  { id: "roles", labelKey: "help.roles.title" },
]

const TEAM: ReadonlyArray<{ title: MessageKey; text: MessageKey }> = [
  { title: "help.team.signIn", text: "help.team.signInText" },
  { title: "help.team.live", text: "help.team.liveText" },
  { title: "help.team.conflict", text: "help.team.conflictText" },
  { title: "help.team.offline", text: "help.team.offlineText" },
  { title: "help.team.update", text: "help.team.updateText" },
  { title: "help.team.backups", text: "help.team.backupsText" },
]

const ROLES: ReadonlyArray<{ title: MessageKey; text: MessageKey }> = [
  { title: "help.roles.owner", text: "help.roles.ownerText" },
  { title: "help.roles.staff", text: "help.roles.staffText" },
  { title: "help.roles.users", text: "help.roles.usersText" },
]

function HelpPage() {
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-8 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.help")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("help.description")}</p>
      </div>
      <div className="grid w-full max-w-5xl gap-8 lg:grid-cols-[12rem_minmax(0,1fr)]">
        <SectionNav
          title={t("nav.help")}
          items={SECTIONS.map(({ id, labelKey }) => ({
            id,
            label: t(labelKey),
          }))}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <SettingsSection
            id="team"
            title={t("help.team.title")}
            description={t("help.team.description")}
          >
            {TEAM.map((row) => (
              <SettingRow
                key={row.title}
                label={t(row.title)}
                description={t(row.text)}
              />
            ))}
          </SettingsSection>
          <SettingsSection
            id="roles"
            title={t("help.roles.title")}
            description={t("help.roles.description")}
          >
            {ROLES.map((row) => (
              <SettingRow
                key={row.title}
                label={t(row.title)}
                description={t(row.text)}
              />
            ))}
          </SettingsSection>
        </div>
      </div>
    </div>
  )
}
