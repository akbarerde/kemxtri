import { z } from "zod"

import { boundedText } from "@/features/projects/schemas"
import { translate } from "@/lib/i18n"

const MAX_PAYMENT_TERMS_DAYS = 365

export const partnerSchema = z.object({
  code: boundedText("partners.code", 20, true),
  name: boundedText("common.name", 80, true),
  contactPerson: boundedText("partners.contactPerson", 60, false),
  phone: boundedText("partners.phone", 30, false),
  email: boundedText("partners.email", 80, false).refine(
    (value) => !value || /^[^@]+@[^@]+$/.test(value),
    {
      error: () =>
        translate("error.partners.invalidEmail", {
          field: translate("partners.email"),
        }),
    }
  ),
  address: boundedText("partners.address", 240, false),
  city: boundedText("partners.city", 60, false),
  taxId: boundedText("partners.taxId", 30, false),
  paymentTermsDays: z
    .string()
    .trim()
    .refine(
      (value) =>
        value === "" ||
        (/^\d+$/.test(value) && Number(value) <= MAX_PAYMENT_TERMS_DAYS),
      {
        error: () =>
          translate("error.partners.paymentTerms", {
            max: MAX_PAYMENT_TERMS_DAYS,
          }),
      }
    )
    .transform(Number),
  notes: boundedText("partners.notes", 500, false),
})

export type PartnerValues = z.input<typeof partnerSchema>
