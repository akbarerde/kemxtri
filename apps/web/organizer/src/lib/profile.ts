import { z } from "zod"
import { languageSchema } from "./i18n/language"

export const profileLimits = {
  name: 80,
  contactPerson: 60,
  phone: 30,
  address: 240,
  city: 60,
  postalCode: 5,
  taxId: 30,
} as const

export type ProfileField = keyof typeof profileLimits

export const profileSchema = z.object({
  name: z.string().trim().min(1).max(profileLimits.name),
  contactPerson: z.string().trim().max(profileLimits.contactPerson),
  phone: z.string().trim().min(1).max(profileLimits.phone),
  address: z.string().trim().max(profileLimits.address),
  city: z.string().trim().max(profileLimits.city),
  postalCode: z
    .string()
    .trim()
    .regex(/^(?:\d{5})?$/),
  taxId: z.string().trim().max(profileLimits.taxId),
  language: languageSchema,
})

export type Profile = z.infer<typeof profileSchema>

/** A loaded profile: `version` goes back with the save it was edited for. */
export type StoredProfile = Profile & { version: number }
