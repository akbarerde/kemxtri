import {
  Outlet,
  RouterProvider,
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
} from "@tanstack/react-router"
import { renderToStaticMarkup } from "react-dom/server"
import { OnboardingApplication } from "@/components/onboarding-application"
import type {
  OnboardingScope,
  OnboardingSnapshot,
} from "@/lib/onboarding-application"

export async function renderOnboarding(
  scope: OnboardingScope,
  snapshot: OnboardingSnapshot
) {
  const root = createRootRoute()
  const site = createRoute({
    id: "_site",
    getParentRoute: () => root,
    loader: () => ({ language: "id" as const }),
    component: Outlet,
  })
  const account = createRoute({
    path: "/onboarding",
    getParentRoute: () => site,
    component: () => (
      <OnboardingApplication
        scope={scope}
        snapshot={snapshot}
        transport={() => Promise.reject(new Error("Rendering must not write"))}
      />
    ),
  })
  const router = createRouter({
    routeTree: root.addChildren([site.addChildren([account])]),
    history: createMemoryHistory({ initialEntries: ["/onboarding"] }),
  })
  await router.load()
  return renderToStaticMarkup(<RouterProvider router={router} />)
}
