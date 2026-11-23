import { IconWorld } from "@tabler/icons-react"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"

import { HeaderButton } from "@/components/header-button"
import { LANGUAGES, setLanguage, useLanguage, useT } from "@/lib/i18n"
import type { Language } from "@/lib/i18n"

/** The globe button: picks the UI language. */
export function LanguageMenu() {
  const language = useLanguage()
  const t = useT()

  return (
    <DropdownMenu>
      <HeaderButton
        label={t("header.language")}
        wrap={(button) => <DropdownMenuTrigger render={button} />}
      >
        <IconWorld />
      </HeaderButton>
      <DropdownMenuContent align="end" className="min-w-44">
        <DropdownMenuGroup>
          <DropdownMenuLabel>{t("header.language")}</DropdownMenuLabel>
          <DropdownMenuRadioGroup
            value={language}
            onValueChange={(value: Language) => setLanguage(value)}
          >
            {LANGUAGES.map(({ code, name }) => (
              <DropdownMenuRadioItem
                key={code}
                value={code}
                lang={code}
                closeOnClick
                className="cursor-pointer"
              >
                {name}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
