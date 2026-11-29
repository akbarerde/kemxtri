import { useRouter } from "@tanstack/react-router"
import { useState } from "react"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { useT } from "@/lib/i18n"
import { languages, languageSchema, setLanguage } from "@/lib/i18n/language"

export function LanguageSwitch() {
  const t = useT()
  const router = useRouter()
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState(false)

  return (
    <div>
      <Select
        value={t.language}
        disabled={busy}
        items={languages.map(({ code, label }) => ({ value: code, label }))}
        onValueChange={async (value) => {
          if (!value) return
          setBusy(true)
          setFailed(false)
          try {
            await setLanguage({
              data: languageSchema.parse(value),
            })
            await router.invalidate()
          } catch {
            setFailed(true)
          } finally {
            setBusy(false)
          }
        }}
      >
        <SelectTrigger aria-label={t("site.language")}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {languages.map(({ code, label }) => (
              <SelectItem key={code} value={code} lang={code}>
                {label}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      {failed && (
        <p role="alert" className="text-sm text-destructive">
          {t("site.languageError")}
        </p>
      )}
    </div>
  )
}
