import { site } from "./en/site"
import { legal } from "./en/legal"
import { account } from "./en/account"
import { prices } from "./en/prices"
import { design } from "./en/design"
import { organizers } from "./en/organizers"
import { activities } from "./en/activities"

export const en = {
  ...site,
  ...legal,
  ...account,
  ...prices,
  ...design,
  ...organizers,
  ...activities,
}
export type MessageKey = keyof typeof en
