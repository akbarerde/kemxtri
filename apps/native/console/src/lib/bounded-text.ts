import { z } from "zod"

import { translate } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/**
 * Trimmed text of at most `max` characters (code points, as the server
 * counts them). The message is made when a field is checked, in the language
 * of the moment.
 */
export function boundedText(
  labelKey: MessageKey,
  max: number,
  required: boolean
) {
  return z
    .string()
    .trim()
    .refine((value) => !required || value.length > 0, {
      error: () => translate("form.required", { field: translate(labelKey) }),
    })
    .refine((value) => Array.from(value).length <= max, {
      error: () =>
        translate("form.tooLong", { field: translate(labelKey), max }),
    })
}
