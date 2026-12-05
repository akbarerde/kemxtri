import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { Outlet, createFileRoute } from "@tanstack/react-router"
import { useEffect, useState } from "react"
import { SiteFooter } from "@/components/site-footer"
import { SiteHeader } from "@/components/site-header"
import { useT } from "@/lib/i18n"
import { getLanguage } from "@/lib/i18n/language"
import { getTranslator } from "@/lib/i18n/translators"
import { getSession } from "@/lib/organizer"
import type { Language } from "@workspace/ui/lib/translator"

function cookieLanguage(): Language {
  return /(?:^|; )lang=en(?:;|$)/.test(document.cookie) ? "en" : "id"
}

export const Route = createFileRoute("/_site")({
  // Load browser-specific data below the prerendered shell.
  loader: async () => {
    const [language, session] = await Promise.all([
      getLanguage().catch(cookieLanguage),
      getSession().catch(() => null),
    ])
    return { language, signedIn: !!session }
  },
  head: ({ loaderData }) => {
    const t = getTranslator(loaderData?.language)
    return {
      meta: [
        { name: "description", content: t("site.description") },
        { title: t("site.title") },
      ],
    }
  },
  component: OrganizerLayout,
})

function OrganizerLayout() {
  const t = useT()
  const [queryClient] = useState(() => new QueryClient())
  useEffect(() => {
    document.documentElement.lang = t.language
  }, [t.language])
  return (
    <div className="flex min-h-svh flex-col">
      <a
        href="#content"
        className="sr-only focus:not-sr-only focus:absolute focus:z-10 focus:bg-background focus:p-3"
      >
        {t("site.skip")}
      </a>
      <SiteHeader />
      <main
        id="content"
        className="mx-auto w-full max-w-6xl flex-1 px-5 py-10 sm:px-8 sm:py-16"
      >
        <QueryClientProvider client={queryClient}>
          <Outlet />
        </QueryClientProvider>
      </main>
      <SiteFooter />
    </div>
  )
}
