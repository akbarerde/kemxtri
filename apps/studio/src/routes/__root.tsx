import {
  Outlet,
  createRootRouteWithContext,
  useRouterState,
} from "@tanstack/react-router"
import type { QueryClient } from "@tanstack/react-query"
import { useEffect, useRef } from "react"
import type { CSSProperties } from "react"
import { SidebarInset, SidebarProvider } from "@kemxtri/ui/components/sidebar"
import { Toaster } from "@kemxtri/ui/components/sonner"
import { TooltipProvider } from "@kemxtri/ui/components/tooltip"

import { AppSidebar } from "@/components/app-sidebar"
import { LaunchScreen } from "@/components/launch/launch-screen"
import { SiteHeader } from "@/components/site-header"
import { useTheme } from "@/lib/theme"
import { useT } from "@/lib/i18n"

export interface RouterContext {
  queryClient: QueryClient
}

export const Route = createRootRouteWithContext<RouterContext>()({
  component: RootLayout,
  notFoundComponent: NotFound,
})

function NotFound() {
  const t = useT()
  return (
    <main className="container mx-auto p-4 pt-16">
      <h1>404</h1>
      <p>{t("app.notFound")}</p>
    </main>
  )
}

/** The dashboard-01 shell: inset sidebar, header, and the routed page. */
function RootLayout() {
  const theme = useTheme()

  return (
    // Tooltips open quickly (Base UI waits 600 ms by default).
    <TooltipProvider delay={100}>
      <LaunchScreen>
        <SidebarProvider
          className="[--sidebar:var(--background)]"
          style={
            {
              "--sidebar-width": "calc(var(--spacing) * 72)",
              "--header-height": "calc(var(--spacing) * 12)",
            } as CSSProperties
          }
        >
          <AppSidebar variant="inset" />
          {/* A panel of fixed height: the header and the panel's edges stay
              put and only the page scrolls, inside RouteContent. */}
          <SidebarInset className="h-svh overflow-hidden md:h-[calc(100svh-1rem)]">
            <SiteHeader />
            <RouteContent />
          </SidebarInset>
        </SidebarProvider>
        <Toaster theme={theme} />
      </LaunchScreen>
    </TooltipProvider>
  )
}

function RouteContent() {
  const content = useRef<HTMLDivElement>(null)
  const pathname = useRouterState({
    select: (state) => state.resolvedLocation?.pathname,
  })

  useEffect(() => {
    if (
      !pathname ||
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      return
    const animation = content.current?.animate(
      [{ opacity: 0.55 }, { opacity: 1 }],
      { duration: 180, easing: "ease-out" }
    )
    return () => animation?.cancel()
  }, [pathname])

  return (
    <div
      ref={content}
      // The page's scroll container (the router restores and resets it).
      data-scroll-restoration-id="page"
      className="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto"
    >
      <Outlet />
    </div>
  )
}
