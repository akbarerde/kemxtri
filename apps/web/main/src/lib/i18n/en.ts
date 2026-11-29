import { site } from "./en/site"
import { legal } from "./en/legal"

export const en = { ...site, ...legal }
export type MessageKey = keyof typeof en
