import { IconArrowRight, IconTicket } from "@tabler/icons-react"
import { useEffect, useState } from "react"
import type { ReactNode } from "react"
import { WebAccount } from "@kemxtri/auth-client/session/web"
import { KemxtriLogo } from "@kemxtri/ui/brand/kemxtri"
import { buttonVariants } from "@kemxtri/ui/components/button"
import {
  type Language,
  type MessageKey,
  initialLanguage,
  languages,
  rememberLanguage,
  translate,
} from "./i18n"

type Sites = { organizer: string }

function useOrganizerUrl() {
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    const controller = new AbortController()
    fetch("/api/sites", { signal: controller.signal })
      .then((response) => (response.ok ? response.json() : null))
      .then((sites: Sites | null) => setUrl(sites?.organizer ?? null))
      .catch(() => setUrl(null))
    return () => controller.abort()
  }, [])
  return url
}

/** The page chrome: header with the language choice, and the content area. */
export function Shell({
  children,
}: {
  children: (language: Language) => ReactNode
}) {
  const [language, setLanguage] = useState<Language>(initialLanguage)
  const t = (key: MessageKey) => translate(language, key)
  useEffect(() => {
    document.documentElement.lang = language
    document.title = translate(language, "site.title")
  }, [language])
  return (
    <div className="flex min-h-svh flex-col">
      <header className="border-b border-border">
        <div className="mx-auto flex w-full max-w-6xl items-center justify-between gap-3 px-5 py-3 sm:px-8">
          <a
            href="/"
            aria-label={t("site.home")}
            className="rounded-sm focus-visible:outline-2 focus-visible:outline-ring"
          >
            <KemxtriLogo className="h-5 text-foreground" />
          </a>
          <label className="flex items-center gap-2 text-sm">
            <span className="sr-only">{t("site.language")}</span>
            <select
              value={language}
              className="h-8 rounded-md border border-input bg-background px-2 text-sm"
              onChange={(event) => {
                const next = event.target.value === "en" ? "en" : "id"
                rememberLanguage(next)
                setLanguage(next)
              }}
            >
              {languages.map(({ code, label }) => (
                <option key={code} value={code} lang={code}>
                  {label}
                </option>
              ))}
            </select>
          </label>
        </div>
      </header>
      <main
        id="content"
        className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-12 px-5 py-10 sm:px-8 sm:py-16"
      >
        {children(language)}
      </main>
    </div>
  )
}

export function App() {
  const organizerUrl = useOrganizerUrl()
  return (
    <Shell>
      {(language) => {
        const t = (key: MessageKey) => translate(language, key)
        return (
          <>
            <section className="flex max-w-3xl flex-col items-start gap-5">
              <IconTicket className="size-8" aria-hidden="true" />
              <h1 className="font-heading text-5xl leading-none font-semibold tracking-tight text-balance sm:text-7xl">
                {t("home.title")}
              </h1>
              <p className="max-w-xl text-lg text-pretty text-muted-foreground">
                {t("home.description")}
              </p>
              <a
                href="/activities"
                className={buttonVariants({ variant: "default" })}
              >
                {t("home.browse")}{" "}
                <IconArrowRight data-icon="inline-end" aria-hidden="true" />
              </a>
              <WebAccount language={language} />
            </section>
            {organizerUrl && (
              <section className="flex max-w-xl flex-col items-start gap-3 border-t border-border pt-6">
                <h2 className="font-heading text-xl font-semibold">
                  {t("home.organizers.title")}
                </h2>
                <p className="text-sm text-muted-foreground">
                  {t("home.organizers.body")}
                </p>
                <a
                  href={organizerUrl}
                  className={buttonVariants({ variant: "outline" })}
                >
                  {t("home.organizers.link")}{" "}
                  <IconArrowRight data-icon="inline-end" aria-hidden="true" />
                </a>
              </section>
            )}
          </>
        )
      }}
    </Shell>
  )
}
