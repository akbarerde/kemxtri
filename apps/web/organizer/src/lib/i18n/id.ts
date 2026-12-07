import type { Message, Messages } from "@kemxtri/ui/lib/translator"
import type { en } from "./en"
import { site } from "./id/site"
import { legal } from "./id/legal"
import { account } from "./id/account"
import { prices } from "./id/prices"
import { design } from "./id/design"
import { organizers } from "./id/organizers"
import { activities } from "./id/activities"

export const id: Messages<typeof en> = {
  ...site,
  ...legal,
  ...account,
  ...prices,
  ...design,
  ...organizers,
  ...activities,
} satisfies Record<keyof typeof en, Message>
