/**
 * Bahasa Indonesia UI copy, split by area under `id/`. Terms follow the
 * glossary in docs/superpowers/specs/2026-11-26-full-translation-design.md.
 */
import type { en } from "./en"
import { shell } from "./id/shell"
import { common } from "./id/common"
import { errors } from "./id/errors"
import { table } from "./id/table"
import { dashboard } from "./id/dashboard"
import { projects } from "./id/projects"
import { wristband } from "./id/wristband"
import { artwork } from "./id/artwork"
import { data } from "./id/data"
import { canvas } from "./id/canvas"
import { generate } from "./id/generate"
import { history } from "./id/history"
import { help } from "./id/help"
import { settings } from "./id/settings"
import { inventory } from "./id/inventory"
import { opname } from "./id/opname"
import { partners } from "./id/partners"
import { finance } from "./id/finance"
import { purchasing } from "./id/purchasing"
import { sales } from "./id/sales"
import { reports } from "./id/reports"
import { erpDashboard } from "./id/erp-dashboard"
import { organizer } from "./id/organizer"
import { session } from "./id/session"
import type { Messages } from "./translator"

export const id: Messages<typeof en> = {
  ...shell,
  ...common,
  ...errors,
  ...table,
  ...dashboard,
  ...projects,
  ...wristband,
  ...artwork,
  ...data,
  ...canvas,
  ...generate,
  ...history,
  ...help,
  ...settings,
  ...inventory,
  ...opname,
  ...partners,
  ...finance,
  ...purchasing,
  ...sales,
  ...reports,
  ...erpDashboard,
  ...organizer,
  ...session,
}
