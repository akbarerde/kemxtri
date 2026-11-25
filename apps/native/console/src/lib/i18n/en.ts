/**
 * English UI copy: the default language and the source of every key.
 * The copy is split by area under `en/`; each `id/` area file must define
 * the same keys (TypeScript checks it).
 */
import { shell } from "./en/shell"

export const en = {
  ...shell,
} as const

export type MessageKey = keyof typeof en
