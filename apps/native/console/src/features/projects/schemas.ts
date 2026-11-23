/**
 * Form rules for projects and wristbands. They mirror the backend's domain
 * limits so most mistakes are caught before a round trip; the backend stays
 * the authority. Lengths count characters (code points), as the backend
 * does, not UTF-16 units.
 */
import { z } from "zod"

import type { WristbandInput } from "../../lib/ipc/bindings"
import { formatQuantity, parseQuantity } from "./quantity"

function boundedText(label: string, max: number, required: boolean) {
  return z
    .string()
    .trim()
    .refine((value) => !required || value.length > 0, `${label} is required`)
    .refine(
      (value) => Array.from(value).length <= max,
      `${label} must be at most ${formatQuantity(max)} characters`,
    )
}

export const projectFormSchema = z.object({
  name: boundedText("Name", 120, true),
  description: boundedText("Description", 2000, false),
})

export type ProjectFormValues = z.input<typeof projectFormSchema>

export const wristbandFormSchema = z.object({
  name: boundedText("Name", 120, true),
  category: boundedText("Category", 40, true),
  quantity: z.string().superRefine((value, ctx) => {
    const parsed = parseQuantity(value)
    if (!parsed.ok) ctx.addIssue({ code: "custom", message: parsed.error })
  }),
  securityCut: z.enum(["left", "right"]),
  qrCode: z.boolean(),
  sequentialNumber: z.boolean(),
})

export type WristbandFormValues = z.input<typeof wristbandFormSchema>

export const WRISTBAND_DEFAULTS: WristbandFormValues = {
  name: "",
  category: "",
  quantity: "",
  securityCut: "left",
  qrCode: true,
  sequentialNumber: true,
}

/** Converts valid form values to the IPC input; throws on a bad quantity. */
export function toWristbandInput(values: WristbandFormValues): WristbandInput {
  const quantity = parseQuantity(values.quantity)
  if (!quantity.ok) throw new Error(quantity.error)
  return {
    name: values.name.trim(),
    category: values.category.trim(),
    quantity: quantity.value,
    securityCut: values.securityCut,
    qrCode: values.qrCode,
    sequentialNumber: values.sequentialNumber,
  }
}
