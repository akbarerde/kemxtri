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
  "nav.codes": "Code Registry",
  "nav.help": "Help",
  "nav.settings": "Settings",
  "nav.recentProjects": "Recent projects",
  "nav.noProjects": "No projects yet",
  "nav.projectsUnavailable": "Couldn’t load projects",
  "nav.openSidebar": "Open sidebar",
  "app.infoUnavailable": "App info unavailable",
  "header.back": "Back",
  "header.forward": "Forward",
  "header.darkMode": "Dark mode",
  "header.language": "Language",
  "window.minimize": "Minimize",
  "window.maximize": "Maximize",
  "window.restore": "Restore",
  "window.close": "Close",
} as const

export type MessageKey = keyof typeof en
