import { IconMoon, IconSun } from "@tabler/icons-react"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { SettingRow, SettingsSection } from "./settings-section"
import { LANGUAGES, setLanguage, useLanguage, useT } from "@/lib/i18n"
import type { Language } from "@/lib/i18n"
import { setTheme, useTheme } from "@/lib/theme"

const isLanguage = (value: unknown): value is Language =>
  LANGUAGES.some((language) => language.code === value)

/** Language and theme, kept per PC. */
export function GeneralSection() {
  const language = useLanguage()
  const theme = useTheme()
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
        <ToggleGroup
          aria-label={t("settings.theme")}
          variant="outline"
          size="sm"
          value={[theme]}
          onValueChange={(next: Array<unknown>) => {
            if (next[0] === "light" || next[0] === "dark") setTheme(next[0])
          }}
        >
          <ToggleGroupItem value="light">
            <IconSun />
            {t("settings.light")}
          </ToggleGroupItem>
          <ToggleGroupItem value="dark">
            <IconMoon />
            {t("settings.dark")}
          </ToggleGroupItem>
        </ToggleGroup>
      </SettingRow>
    </SettingsSection>
  )
}
