/**
 * Form rules for projects and wristbands. They mirror the backend's domain
 * limits so most mistakes are caught before a round trip; the backend stays
 * the authority. Lengths count characters (code points), as the backend
 * does, not UTF-16 units.
 */
import { z } from "zod"

import type { SecurityCutDto, WristbandInput } from "../../lib/ipc/bindings"
import { translate } from "../../lib/i18n"
import type { MessageKey } from "../../lib/i18n"
import { QUANTITY_MAX, QUANTITY_MIN, parseQuantity } from "./quantity"
import type { QuantityError } from "./quantity"

// Messages are made when a field is checked, in the language of the moment.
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

/** What is wrong with a typed quantity, in the UI language. */
export function quantityErrorMessage(error: QuantityError): string {
  switch (error) {
    case "empty":
      return translate("wristband.quantityEmpty")
    case "format":
      return translate("wristband.quantityFormat")
    case "range":
      return translate("wristband.quantityRange", {
        min: QUANTITY_MIN,
        max: QUANTITY_MAX,
      })
  }
}

export const projectFormSchema = z.object({
  name: boundedText("common.name", 120, true),
  description: boundedText("common.description", 2000, false),
})

export type ProjectFormValues = z.input<typeof projectFormSchema>

export const wristbandFormSchema = z.object({
  name: boundedText("common.name", 120, true),
  description: boundedText("common.description", 500, false),
  category: boundedText("wristband.category", 40, true),
  material: boundedText("wristband.material", 40, true),
  quantity: z.string().superRefine((value, ctx) => {
    const parsed = parseQuantity(value)
    if (!parsed.ok) {
      ctx.addIssue({
        code: "custom",
        message: quantityErrorMessage(parsed.error),
      })
    }
  }),
})

export type WristbandFormValues = z.input<typeof wristbandFormSchema>

export const WRISTBAND_DEFAULTS: WristbandFormValues = {
  name: "",
  description: "",
  category: "",
  material: "",
  quantity: "",
}

/**
 * Converts valid form values to the IPC input; the security cut is set on
 * the Artwork tab, so it is passed through. Throws on a bad quantity.
 */
export function toWristbandInput(
  values: WristbandFormValues,
  securityCut: SecurityCutDto
): WristbandInput {
  const quantity = parseQuantity(values.quantity)
  if (!quantity.ok) throw new Error(quantityErrorMessage(quantity.error))
  return {
    name: values.name.trim(),
    description: values.description.trim(),
    category: values.category.trim(),
    material: values.material.trim(),
    quantity: quantity.value,
    securityCut,
  }
}
