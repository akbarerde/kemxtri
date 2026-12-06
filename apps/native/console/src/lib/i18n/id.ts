/**
 * Bahasa Indonesia UI copy, split by area under `id/`. Terms follow the
 * glossary in the full-translation spec (removed from the tree in R-01; see git history).
 */
import type { en } from "./en"
import { shell } from "./id/shell"
import { common } from "./id/common"
import { errors } from "./id/errors"
import { table } from "./id/table"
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
