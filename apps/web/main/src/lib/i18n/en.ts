import { site } from "./en/site"
import { legal } from "./en/legal"
import { account } from "./en/account"

export const en = { ...site, ...legal, ...account }
export type MessageKey = keyof typeof en
