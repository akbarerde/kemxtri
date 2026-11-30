import { createRouter } from "@tanstack/react-router"
import type { QueryClient } from "@tanstack/react-query"

import { routeTree } from "./routeTree.gen"
import { PageSkeleton } from "./components/page-skeleton"
import { RouteError } from "./components/route-error"

export function createAppRouter(queryClient: QueryClient) {
  return createRouter({
    routeTree,
    context: { queryClient },
    scrollRestoration: true,
    // The page scrolls inside the panel, not the window.
    scrollToTopSelectors: ['[data-scroll-restoration-id="page"]'],
    defaultPendingComponent: PageSkeleton,
    defaultErrorComponent: RouteError,
    defaultPendingMs: 150,
    defaultPendingMinMs: 180,
    defaultPreload: "intent",
    defaultPreloadStaleTime: 0,
  })
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>
  }
}
