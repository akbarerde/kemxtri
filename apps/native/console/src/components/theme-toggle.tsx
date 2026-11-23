import { Switch } from "@workspace/ui/components/switch"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { useT } from "@/lib/i18n"
import { setTheme, useTheme } from "@/lib/theme"

/** The dark mode switch, with a tooltip. */
export function ThemeToggle() {
  const dark = useTheme() === "dark"
  const t = useT()
  const label = t("header.darkMode")

  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <label className="flex h-8 cursor-pointer items-center px-1.5" />
        }
      >
        <Switch
          className="cursor-pointer"
          aria-label={label}
          checked={dark}
          onCheckedChange={(checked) => setTheme(checked ? "dark" : "light")}
        />
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  )
}
