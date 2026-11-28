import { z } from "zod"

import { parseNumber } from "./format"
import { getTranslator, translate } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/**
 * A typed number field (kept as text while typing, in the UI language).
 * An empty field is 0 unless `required`; `positive` also refuses 0. The
 * backend checks the unit's decimals and the range.
 */
export function numberText(
  labelKey: MessageKey,
  { required = false, positive = false } = {}
) {
  const field = () => translate(labelKey)
  return z
    .string()
    .refine((value) => !required || value.trim() !== "", {
      error: () => translate("form.required", { field: field() }),
    })
    .refine(
      (value) =>
        value.trim() === "" ||
        parseNumber(value, getTranslator(), !required) !== null,
      { error: () => translate("inventory.numberInvalid", { field: field() }) }
    )
    .refine(
      (value) =>
        !positive ||
        value.trim() === "" ||
        (parseNumber(value, getTranslator()) ?? 0) > 0,
      { error: () => translate("inventory.numberPositive", { field: field() }) }
    )
}
