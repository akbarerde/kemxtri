import { HeadContent, Scripts, createRootRoute } from "@tanstack/react-router"
import type { ReactNode } from "react"
import { NotFound } from "@/components/not-found"
import { useT } from "@/lib/i18n"
import { getTranslator } from "@/lib/i18n/translators"

import "@workspace/ui/globals.css"

export const Route = createRootRoute({
  ssr: false,
  head: () => {
    const t = getTranslator()
    return {
      meta: [
        { charSet: "utf-8" },
        { name: "viewport", content: "width=device-width, initial-scale=1" },
        { name: "referrer", content: "no-referrer" },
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
  shellComponent: RootDocument,
})

function PageError() {
  const t = useT()
  return <p role="alert">{t("site.error")}</p>
}

function RootDocument({ children }: { children: ReactNode }) {
  return (
    <html lang="id" suppressHydrationWarning>
      <head>
        <script src="/theme-init.js" />
        <HeadContent />
      </head>
      <body>
        {children}
        <Scripts />
      </body>
    </html>
  )
}
