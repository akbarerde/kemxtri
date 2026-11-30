import {
  HeadContent,
  Link,
  Outlet,
  createRootRoute,
} from "@tanstack/react-router"
import { useEffect, useState } from "react"
import { QueryClient, QueryClientProvider } from "@tanstack/react-query"
import { SiteFooter } from "@/components/site-footer"
import { SiteHeader } from "@/components/site-header"
import { useT } from "@/lib/i18n"
import { getLanguage } from "@/lib/i18n/language"
import { getTranslator } from "@/lib/i18n/translators"
import { getSession } from "@/lib/organizer"
import type { Language } from "@workspace/ui/lib/translator"

// While the database is down the language and the session cannot be read.
// The pages that do not need an account still open: the language falls back
// to the `lang` cookie and the visitor looks signed out.
function cookieLanguage(): Language {
  return /(?:^|; )lang=en(?:;|$)/.test(document.cookie) ? "en" : "id"
}

export const Route = createRootRoute({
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
        { charSet: "utf-8" },
        { name: "viewport", content: "width=device-width, initial-scale=1" },
        { name: "description", content: t("site.description") },
        { title: t("site.title") },
      ],
      links: [
        { rel: "icon", href: "/favicon.svg", type: "image/svg+xml" },
        { rel: "icon", href: "/favicon.ico", sizes: "any" },
        { rel: "manifest", href: "/manifest.json" },
      ],
    }
  },
  errorComponent: PageError,
  notFoundComponent: NotFound,
  component: RootDocument,
})

function NotFound() {
  const t = useT()
  return (
    <section className="flex flex-col gap-3">
      <h1 className="font-heading text-4xl font-semibold">
        404 · {t("site.notFound")}
      </h1>
      <Link to="/" className="underline underline-offset-4">
        {t("site.backHome")}
      </Link>
    </section>
  )
}

function PageError() {
  const t = useT()
  return <p role="alert">{t("site.error")}</p>
}

function RootDocument() {
  const t = useT()
  const [queryClient] = useState(() => new QueryClient())
  useEffect(() => {
    document.documentElement.lang = t.language
  }, [t.language])
  return (
    <div className="flex min-h-svh flex-col">
      <HeadContent />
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
