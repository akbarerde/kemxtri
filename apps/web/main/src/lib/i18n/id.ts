import type { Message, Messages } from "@workspace/ui/lib/translator"
import type { en } from "./en"
import { site } from "./id/site"
import { legal } from "./id/legal"

export const id: Messages<typeof en> = { ...site, ...legal } satisfies Record<
  keyof typeof en,
  Message
>
