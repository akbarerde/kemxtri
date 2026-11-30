import { IconDeviceDesktop, IconMoon, IconSun } from "@tabler/icons-react"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"

import { SettingRow, SettingsSection } from "./settings-section"
import { LANGUAGES, setLanguage, useLanguage, useT } from "@/lib/i18n"
import type { Language, MessageKey } from "@/lib/i18n"
import { setThemePreference, useThemePreference } from "@/lib/theme"
import type { ThemePreference } from "@/lib/theme"

const isLanguage = (value: unknown): value is Language =>
  LANGUAGES.some((language) => language.code === value)

const themes: ReadonlyArray<{
  value: ThemePreference
  labelKey: MessageKey
  icon: React.ReactNode
}> = [
  { value: "light", labelKey: "settings.light", icon: <IconSun /> },
  { value: "dark", labelKey: "settings.dark", icon: <IconMoon /> },
  { value: "system", labelKey: "settings.system", icon: <IconDeviceDesktop /> },
]

const isThemePreference = (value: unknown): value is ThemePreference =>
  themes.some((theme) => theme.value === value)

/** Language and theme, kept per PC. */
export function GeneralSection() {
  const language = useLanguage()
  const themePreference = useThemePreference()
  const t = useT()

  return (
    <SettingsSection
      id="general"
      title={t("settings.general.title")}
      description={t("settings.general.description")}
    >
      <SettingRow
        label={t("settings.language")}
        description={t("settings.languageText")}
      >
        <Select
          value={language}
          onValueChange={(next) => {
            if (isLanguage(next)) setLanguage(next)
          }}
          items={LANGUAGES.map(({ code, name }) => ({
            label: name,
            value: code,
          }))}
        >
          <SelectTrigger
            size="sm"
            className="w-48"
            aria-label={t("settings.language")}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent align="end" alignItemWithTrigger={false}>
            <SelectGroup>
              {LANGUAGES.map(({ code, name }) => (
                <SelectItem key={code} value={code} lang={code}>
                  {name}
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
      </SettingRow>
      <SettingRow
        label={t("settings.theme")}
        description={t("settings.themeText")}
      >
        <Select
          value={themePreference}
          onValueChange={(next) => {
            if (isThemePreference(next)) setThemePreference(next)
          }}
          items={themes.map(({ value, labelKey }) => ({
            label: t(labelKey),
            value,
          }))}
        >
          <SelectTrigger
            size="sm"
            className="w-48"
            aria-label={t("settings.theme")}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent align="end" alignItemWithTrigger={false}>
            <SelectGroup>
              {themes.map(({ value, labelKey, icon }) => (
                <SelectItem key={value} value={value}>
                  {icon}
                  {t(labelKey)}
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
      </SettingRow>
    </SettingsSection>
  )
}
