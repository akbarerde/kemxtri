import { randomBytes } from "node:crypto"
import { parseArgs } from "node:util"
import { z } from "zod"
import { auth, authPool, migrateAuth } from "./server/auth"

const ownerInput = z.object({
  email: z.email().max(80),
  name: z.string().trim().min(1).max(80),
})

async function createOwner() {
  if (process.argv[2] !== "create-owner") {
    throw new Error(
      "Usage: node dist/cli.js create-owner --email <email> --name <name>"
    )
  }
  const { values } = parseArgs({
    args: process.argv.slice(3),
    options: { email: { type: "string" }, name: { type: "string" } },
  })
  const { email, name } = ownerInput.parse({
    email: values.email?.trim().toLowerCase(),
    name: values.name,
  })
  const pool = authPool()
  try {
    await migrateAuth()
    const instance = auth()
    const { adapter, password: passwords } = await instance.$context
    const password = randomBytes(24).toString("base64url")
    const hash = await passwords.hash(password)
    const now = new Date()
    await adapter.transaction(async (tx) => {
      const { id } = await tx.create<typeof instance.$Infer.Session.user>({
        model: "user",
        data: {
          email,
          name,
          emailVerified: true,
          kind: "internal",
          role: "owner",
          disabled: false,
          createdAt: now,
          updatedAt: now,
        },
        select: ["id"],
      })
      await tx.create({
        model: "account",
        data: {
          accountId: id,
          userId: id,
          providerId: "credential",
          password: hash,
          createdAt: now,
          updatedAt: now,
        },
      })
    })
    console.log(`Owner created for ${email}\nPassword: ${password}`)
  } finally {
    await pool.end()
  }
}

try {
  await createOwner()
} catch (error) {
  console.error(
    error instanceof Error ? error.message : "Could not create the Owner."
  )
  process.exitCode = 1
}
