import { createServerFn } from "@tanstack/react-start"
import { profileSchema } from "@/lib/profile"
import { db } from "./db"
import { readLanguage, writeLanguage } from "./language"
import { requireUser } from "./session-state"

export const getProfile = createServerFn().handler(async () => {
  const { user } = await requireUser()
  const row = db()
    .prepare(
      `SELECT name, contact_person AS contactPerson, phone, address, city,
      postal_code AS postalCode, tax_id AS taxId, language FROM profiles WHERE user_id = ?`
    )
    .get(user.id)
  if (row) return profileSchema.parse(row)
  return {
    name: user.name,
    contactPerson: "",
    phone: "",
    address: "",
    city: "",
    postalCode: "",
    taxId: "",
    language: readLanguage(),
  }
})

export const saveProfile = createServerFn({ method: "POST" })
  .validator(profileSchema)
  .handler(async ({ data }) => {
    const { user } = await requireUser()
    db()
      .prepare(
        `INSERT INTO profiles (
      user_id, name, contact_person, phone, address, city, postal_code, tax_id, language, updated_at_ms
    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(user_id) DO UPDATE SET
      name = excluded.name,
      contact_person = excluded.contact_person,
      phone = excluded.phone,
      address = excluded.address,
      city = excluded.city,
      postal_code = excluded.postal_code,
      tax_id = excluded.tax_id,
      language = excluded.language,
      updated_at_ms = excluded.updated_at_ms`
      )
      .run(
        user.id,
        data.name,
        data.contactPerson,
        data.phone,
        data.address,
        data.city,
        data.postalCode,
        data.taxId,
        data.language,
        Date.now()
      )
    writeLanguage(data.language)
  })
