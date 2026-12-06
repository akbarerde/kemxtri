import { site } from "./en/site"
import { legal } from "./en/legal"
import { account } from "./en/account"
import { prices } from "./en/prices"
import { design } from "./en/design"
import { organizers } from "./en/organizers"

export const en = {
  ...site,
  ...legal,
  ...account,
  ...prices,
  ...design,
  ...organizers,
}
export type MessageKey = keyof typeof en
