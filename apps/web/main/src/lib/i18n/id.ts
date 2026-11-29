import type { Message, Messages } from "@workspace/ui/lib/translator"
import type { en } from "./en"
import { site } from "./id/site"
import { legal } from "./id/legal"
import { account } from "./id/account"
import { prices } from "./id/prices"

export const id: Messages<typeof en> = {
  ...site,
  ...legal,
  ...account,
  ...prices,
} satisfies Record<keyof typeof en, Message>
