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
import { LANGUAGES, setLanguage, useLanguage } from "@/lib/i18n"
import type { Language } from "@/lib/i18n"
import { setTheme, useTheme } from "@/lib/theme"

const isLanguage = (value: unknown): value is Language =>
  LANGUAGES.some((language) => language.code === value)

/** Language and theme: the same choices as the header's globe and switch. */
export function GeneralSection() {
  const language = useLanguage()
  const theme = useTheme()

  return (
    <SettingsSection
      id="general"
      title="General"
      description="How KEMXTRI Console looks on this PC."
    >
      <SettingRow
        label="Language"
        description="The language of the sidebar and the header."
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
          <SelectTrigger size="sm" className="w-48" aria-label="Language">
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
        label="Theme"
        description="Follows Windows until you pick the other theme."
      >
        <ToggleGroup
          aria-label="Theme"
          variant="outline"
          size="sm"
          value={[theme]}
          onValueChange={(next: Array<unknown>) => {
            if (next[0] === "light" || next[0] === "dark") setTheme(next[0])
          }}
        >
          <ToggleGroupItem value="light">
            <IconSun />
            Light
          </ToggleGroupItem>
          <ToggleGroupItem value="dark">
            <IconMoon />
            Dark
          </ToggleGroupItem>
        </ToggleGroup>
      </SettingRow>
    </SettingsSection>
  )
}
