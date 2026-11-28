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

- **Tab bar** (revised 2026-11-28 by the user, after an editor-style
  reference): an icon-only bar in the sidebar footer, under a top border,
  thin vertical dividers between the icons, the active one on
  `sidebar-accent`, each named by a tooltip and `aria-current="page"`.
  Collapsed to icons, the three stack in the footer.
- **Studio tab:** Dashboard, Projects (Overview, History), Registry. The
  "Studio" group label is dropped (the tab already names it).
- **ERP tab:** Warehouse (Inventory), Documents (DO, PO, Invoice,
  Quotation), Database (Customer), with their group labels as today.
- **Chat tab:** one item, Chat → `/chat` (icon `IconMessages`, so it differs
  from the tab's `IconMessageCircle`), a new `SoonPage` route.
- **Always:** Help and Settings as icons on the right of the foot bar (user
  decision 2026-11-28, out of the menu); collapsed, under the tabs after a
  divider. No full-width line above the bar.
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
