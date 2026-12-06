import {
  Outlet,
  createRootRouteWithContext,
  useLocation,
  useNavigate,
  useRouter,
  useRouterState,
  useSearch,
} from "@tanstack/react-router"
import { useQueryClient } from "@tanstack/react-query"
import type { QueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { useEffect, useRef, useState } from "react"
import type { CSSProperties } from "react"
import { SidebarInset, SidebarProvider } from "@kemxtri/ui/components/sidebar"
import { Toaster } from "@kemxtri/ui/components/sonner"
import { TooltipProvider } from "@kemxtri/ui/components/tooltip"

import { useSession } from "@kemxtri/auth-client/session"

import { AppSidebar } from "@/components/app-sidebar"
import { OfflineBanner } from "@/components/offline-banner"
import { SignInShell } from "@/components/sign-in-shell"
import { CONFLICT_TOAST, setReloadHandler } from "@/lib/conflict"
import { safeNext } from "@/lib/next-path"
import { useServerEvents } from "@/lib/server-events"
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
  const session = useSession()
  const router = useRouter()
  const navigate = useNavigate()
  const location = useLocation()
  const onSignIn = location.pathname === "/sign-in"
  const next = safeNext(useSearch({ strict: false }).next)
  const signedIn = session.status === "signedIn"
  const queryClient = useQueryClient()
  // Reload (after a lost race): refetch everything and start the page over.
  const [reloadKey, setReloadKey] = useState(0)
  useEffect(() => {
    setReloadHandler(() => {
      toast.dismiss(CONFLICT_TOAST)
      void queryClient.invalidateQueries()
      setReloadKey((key) => key + 1)
    })
  }, [queryClient])
  useServerEvents()

  // Signed out (first start, Sign out, a session the server ended): go to
  // sign-in and remember the page. After signing in, open it again.
  useEffect(() => {
    if (session.status === "signedOut" && !onSignIn) {
      void navigate({
        to: "/sign-in",
        search: { next: safeNext(location.href) },
        replace: true,
      })
    } else if (signedIn && onSignIn) {
      router.history.replace(next ?? "/erp")
    }
  }, [
    session.status,
    signedIn,
    onSignIn,
    location.href,
    next,
    navigate,
    router,
  ])

  // Loaders that ran before sign-in had no session: run them again.
  useEffect(() => {
    if (signedIn) void router.invalidate()
  }, [signedIn, router])

  return (
    // Tooltips open quickly (Base UI waits 600 ms by default).
    <TooltipProvider delay={100}>
      <LaunchScreen>
        {!signedIn ? (
          <SignInShell />
        ) : onSignIn ? null : (
          <SidebarProvider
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
              <OfflineBanner />
              <RouteContent key={reloadKey} />
            </SidebarInset>
          </SidebarProvider>
        )}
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
