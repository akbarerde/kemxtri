# Sidebar tabs: Studio, ERP, Chat

Date: 2026-11-28 · Size: small change · Status: approved approach A

## Intent

The Console sidebar is one long list that mixes the wristband studio with
the business (ERP) pages. Split it into three tabs, **Studio**, **ERP** and
**Chat**, so the sidebar only shows the menu of the area you are working in.
Chat does not exist yet: it gets a "Soon" page, like the Documents pages.

## Goals / non-goals

- Goals: three tabs in the sidebar's foot bar; each tab shows only its menu;
  Help and Settings sit on the right of that bar on every tab; works expanded, collapsed to
  icons, and as the mobile sheet; English and Bahasa Indonesia.
- Non-goals: any real chat feature (backend, data, messages); moving or
  changing the pages themselves.
- Anti-goal: a sidebar that shows a menu with nothing highlighted while you
  are on a page, or an empty Chat menu.

## Approaches

- **A. Tabs follow the page (picked).** The active tab is derived from the
  current route; clicking a tab opens its home page (Studio → Dashboard
  `/`, ERP → Inventory `/inventory`, Chat → `/chat`). The sidebar always
  matches the page and Chat never shows an empty list.
- B. Tabs only switch the menu, remembered locally, without navigating.
  Rejected: the menu can disagree with the page (nothing highlighted), and
  Chat would be an empty list.

## Design

- **Tab bar** (revised 2026-11-28 by the user): under the sidebar panel
  (page color, rounded) on the app's frame (#18181B in dark), icons only
  with tooltips, no dividers. The active tab takes the page color and hangs
  from the panel's bottom edge (concave corners); the tabs start flush with
  the panel's left edge, and the first tab squares the panel's bottom-left
  corner, so tab and panel read as
  one. Help and Settings sit on the right of the bar. The active tab shows
  its icon only, named by its tooltip like the others (user decision
  2026-11-30, replacing icon + label). Collapsed to icons, the bar is a
  column and the three tabs merge into one button (user decision
  2026-11-30): it shows the active tab on a page-colored tile and opens a
  menu of Studio, ERP and Chat (the active one checked) to switch. Help
  and Settings merge the same way into one ghost button (showing the open
  one, else Settings) under it.
- **Studio tab:** Dashboard, Projects, Registry, History (no submenu: user
  decision 2026-11-28), then Recent Projects: the five projects changed last
  (by `updatedAtMs`), hidden while empty or collapsed to icons. An open
  project from that list lights its entry instead of Projects. The
  "Studio" group label is dropped (the tab already names it).
- **ERP tab:** Sales, Purchasing, Inventory, Finance, Reports, each a menu
  that opens to its pages (superseded by the ERP skeleton, see
  2026-11-28-erp-skeleton-design.md).
- **Chat tab:** one item, Chat → `/chat` (icon `IconMessages`, so it differs
  from the tab's `IconMessageCircle`), a new `SoonPage` route.
- **Always:** Help and Settings as icons on the right of the bar (user
  decision 2026-11-28, out of the menu); collapsed, under the tabs.
- **Route → tab:** `/`, `/projects*`, `/exports*`, `/codes*` → Studio;
  `/inventory`, `/delivery-orders`, `/purchase-orders`, `/invoices`,
  `/quotations`, `/customers` → ERP; `/chat` → Chat.
- **i18n:** new keys `nav.tab.studio` / `nav.tab.erp` / `nav.tab.chat` and
  `nav.chat` (EN "Chat"; ID "Studio", "ERP", "Chat").

## Builder's calls (correctable)

- On `/help` and `/settings`, which belong to no tab, the sidebar keeps the
  tab you came from (in-memory, defaults to Studio).
- Clicking the already active tab still opens its home page.
- The header's Back/Forward trail is unchanged (only `/` and `/projects`
  start it over). Making `/inventory` a root was tried and dropped: the
  trail ignores the query, so Back died after "Open inventory" in the
  wristband form and between Inventory sections.
- Tab icons: Tabler `IconPalette` (Studio), `IconBuildingWarehouse` (ERP),
  `IconMessageCircle` (Chat).
