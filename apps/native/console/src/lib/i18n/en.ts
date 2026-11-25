/**
 * English UI copy: the default language and the source of every key.
 * Each language file must define the same keys (TypeScript checks it).
 */
export const en = {
  "nav.dashboard": "Dashboard",
  "nav.studio": "Studio",
  "nav.projects": "Projects",
  "nav.overview": "Overview",
  "nav.history": "History",
  "nav.codes": "Registry",
  "nav.warehouse": "Warehouse",
  "nav.inventory": "Inventory",
  "nav.documents": "Documents",
  "nav.deliveryOrder": "Delivery Order",
  "nav.purchaseOrder": "Purchase Order",
  "nav.invoice": "Invoice",
  "nav.quotation": "Quotation",
  "nav.database": "Database",
  "nav.customer": "Customer",
  "nav.help": "Help",
  "nav.settings": "Settings",
  "nav.openSidebar": "Open sidebar",
  "page.inventory.description": "Stock kept in the warehouse.",
  "page.soon.title": "Soon",
  "page.soon.description": "This page is on its way.",
  "header.back": "Back",
  "header.forward": "Forward",
  "window.minimize": "Minimize",
  "window.maximize": "Maximize",
  "window.restore": "Restore",
  "window.close": "Close",
} as const

export type MessageKey = keyof typeof en
