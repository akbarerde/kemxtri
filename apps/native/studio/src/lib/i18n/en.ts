/**
 * English UI copy: the default language and the source of every key.
 * The copy is split by area under `en/`; each `id/` area file must define
 * the same keys (TypeScript checks it).
 */
import { shell } from "./en/shell"
import { common } from "./en/common"
import { errors } from "./en/errors"
import { table } from "./en/table"
import { dashboard } from "./en/dashboard"
import { projects } from "./en/projects"
import { wristband } from "./en/wristband"
import { artwork } from "./en/artwork"
import { data } from "./en/data"
import { canvas } from "./en/canvas"
import { generate } from "./en/generate"
import { history } from "./en/history"
import { help } from "./en/help"
import { settings } from "./en/settings"
import { session } from "./en/session"
import { sync } from "./en/sync"
import { sharing } from "./en/sharing"

export const en = {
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
} as const

export type MessageKey = keyof typeof en
