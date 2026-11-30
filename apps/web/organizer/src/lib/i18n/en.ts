import { site } from "./en/site"
import { legal } from "./en/legal"
import { account } from "./en/account"
import { prices } from "./en/prices"

export const en = { ...site, ...legal, ...account, ...prices }
export type MessageKey = keyof typeof en
