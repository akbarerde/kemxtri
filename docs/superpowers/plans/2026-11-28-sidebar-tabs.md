# Sidebar Tabs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split the Console sidebar into three route-driven tabs: Studio, ERP and Chat (Soon).

**Architecture:** A pure module maps a pathname to a tab and owns the tab homes; a `SidebarTabs` component renders the segmented control (stacked icons when collapsed); `AppSidebar` picks the menu groups by the active tab. `/help` and `/settings` keep the last tab via a ref.

**Tech Stack:** React 19, TanStack Router (file routes), `@workspace/ui` sidebar, Tabler icons, `lib/i18n`.

**Spec:** `docs/superpowers/specs/2026-11-28-sidebar-tabs-design.md`

## Global Constraints

- No test files or test tooling in the repo; verify with typecheck/lint/build and throwaway scripts in the session scratchpad.
- Every UI string goes through `useT()`; add keys to both `lib/i18n/en/shell.ts` and `lib/i18n/id/shell.ts`.
- Labels: `nav.tab.studio` "Studio"/"Studio", `nav.tab.erp` "ERP"/"ERP", `nav.tab.chat` "Chat"/"Chat", `nav.chat` "Chat"/"Chat".
- Tab icons: `IconPalette` (Studio), `IconBuildingWarehouse` (ERP), `IconMessageCircle` (Chat).
- Gate before merge: `pnpm check` green.

## Review Focus

- Deep links (`/projects/<id>/...`, `/exports`, `/inventory?section=history`) must select the right tab on first render.
- `/help` and `/settings` opened first (no previous tab) show Studio; opened from ERP they keep ERP.
- Collapsed to icons: tabs stay reachable as three tooltip buttons; the mobile sheet closes after a tab click.
- Unknown paths (404) fall back to the remembered tab, never crash.
- Back/Forward: tab homes `/`, `/inventory`, `/chat` restart the trail.

---

### Task 1: Tab model and Chat route

**Files:**
- Create: `apps/native/console/src/lib/sidebar-tabs.ts`
- Create: `apps/native/console/src/routes/chat.tsx`
- Modify: `apps/native/console/src/lib/history-trail.ts` (`ROOT_PATHS`)
- Modify: `apps/native/console/src/lib/i18n/{en,id}/shell.ts`

**Interfaces:**
- Produces: `type SidebarTab = "studio" | "erp" | "chat"`; `const tabHome: Record<SidebarTab, "/" | "/inventory" | "/chat">`; `function tabForPath(pathname: string): SidebarTab | undefined` (undefined for `/help`, `/settings` and unknown paths). Pure, no imports.

- [ ] **Step 1:** Implement `tabForPath` with prefix lists: studio `/` (exact), `/projects`, `/exports`, `/codes`; erp `/inventory`, `/delivery-orders`, `/purchase-orders`, `/invoices`, `/quotations`, `/customers`; chat `/chat`. Match a prefix only on a segment boundary (`/codes` matches `/codes/x`, not `/codesx`).
- [ ] **Step 2:** Scratch check (scratchpad, not committed) importing the module via `node --experimental-strip-types`: `/`→studio, `/projects/abc/wristbands`→studio, `/exports`→studio, `/inventory`→erp, `/customers`→erp, `/chat`→chat, `/help`→undefined, `/settings`→undefined, `/nope`→undefined. Expected: all pass.
- [ ] **Step 3:** Add `routes/chat.tsx` as `SoonPage titleKey="nav.chat" icon={<IconMessageCircle />}`; add the four i18n keys; add `/inventory` and `/chat` to `ROOT_PATHS` (update its comment).
- [ ] **Step 4:** `pnpm --filter console typecheck` (regenerates nothing; run `vite build` if `routeTree.gen.ts` needs the new route). Expected: no errors.
- [ ] **Step 5:** Commit `feat(shell): sidebar tab model and Chat soon page`.

### Task 2: Tab bar and tabbed sidebar

**Files:**
- Create: `apps/native/console/src/components/sidebar-tabs.tsx`
- Modify: `apps/native/console/src/components/app-sidebar.tsx`
- Modify: `apps/native/console/src/components/nav-studio.tsx` (drop the "Studio" group label)
- Modify: `apps/native/console/src/components/nav-main.tsx` (`NavPath` gains `"/chat"`)

**Interfaces:**
- Consumes: `SidebarTab`, `tabHome`, `tabForPath` from Task 1.
- Produces: `function SidebarTabs({ active }: { active: SidebarTab }): JSX.Element`; `function useSidebarTab(): SidebarTab` (in `sidebar-tabs.tsx`; route tab, else last route tab kept in a `useRef`, default `"studio"`).

- [ ] **Step 1:** `SidebarTabs`: expanded → a `SidebarGroup` holding a three-button segmented row (`bg-sidebar-accent` track, active button `bg-background shadow-sm`, `aria-current="page"` on the active one), each a `Link` to `tabHome[tab]` with icon + label; collapsed (`!isMobile && state === "collapsed"`) → a `SidebarMenu` of three `SidebarMenuButton`s with `tooltip`, `isActive`, then `SidebarSeparator`. On mobile, a click calls `setOpenMobile(false)`.
- [ ] **Step 2:** `AppSidebar`: render `<SidebarTabs active={tab} />` at the top of `SidebarContent`; then by tab — studio: `NavMain(navMain)`, `NavStudio`; erp: `NavWarehouse`, Documents, Database; chat: `NavMain` with `{ titleKey: "nav.chat", to: "/chat", icon: <IconMessageCircle /> }`; Help/Settings always last with `mt-auto`.
- [ ] **Step 3:** `pnpm --filter console typecheck && pnpm --filter console lint`. Expected: clean.
- [ ] **Step 4:** Run the app (`pnpm tauri dev` from `apps/native/console`) or vite with a browser and check each Review Focus line: deep links, Help/Settings memory, collapsed icons + tooltips, mobile sheet closing, light and dark.
- [ ] **Step 5:** Commit `feat(shell): Studio, ERP and Chat tabs in the sidebar`.

### Task 3: Docs and merge

- [ ] **Step 1:** Update `docs/DESIGN.md` §11.16 (Sidebar) with one row: "Tabs: Studio / ERP / Chat, follow the route".
- [ ] **Step 2:** `pnpm check` from the repo root. Expected: green.
- [ ] **Step 3:** Commit, merge `feat/sidebar-tabs` into `master` (fast-forward), delete the branch, restart the user's dev app.
