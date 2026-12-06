/**
 * Bahasa Indonesia UI copy, split by area under `id/`. Terms follow the
 * glossary in the full-translation spec (removed from the tree in R-01; see git history).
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
import { session } from "./id/session"
import { sync } from "./id/sync"
import { sharing } from "./id/sharing"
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
  ...session,
  ...sync,
  ...sharing,
}
