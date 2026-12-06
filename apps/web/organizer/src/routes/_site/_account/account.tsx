import { createFileRoute, useRouter } from "@tanstack/react-router"
import { z } from "zod"
import { useState } from "react"
import type { FormEvent } from "react"
import { Button } from "@kemxtri/ui/components/button"
import {
  Field,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@kemxtri/ui/components/field"
import { Input } from "@kemxtri/ui/components/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@kemxtri/ui/components/select"
import { signOutWeb } from "@kemxtri/auth-client"
import { useT } from "@/lib/i18n"
import { languages } from "@/lib/i18n/language"
import { profileLimits, profileSchema } from "@/lib/profile"
import type { ProfileField } from "@/lib/profile"
import { OrganizerRequestError, getProfile, saveProfile } from "@/lib/organizer"
import { OrganizerSwitcher } from "@/components/organizer-switcher"
import { listOrganizers, selectContext } from "@/lib/organizers"

export const Route = createFileRoute("/_site/_account/account")({
  validateSearch: z.object({
    organizer: z.string().optional().catch(undefined),
  }),
  loaderDeps: ({ search }) => ({ organizer: search.organizer }),
  loader: async ({ deps }) => {
    const [profile, contexts] = await Promise.all([
      getProfile(),
      listOrganizers().catch(() => undefined),
    ])
    return {
      profile,
      contexts,
      selected: contexts && selectContext(contexts, deps.organizer),
      unknownRequested: Boolean(
        contexts && deps.organizer && !selectContext(contexts, deps.organizer)
      ),
    }
  },
  component: Account,
})

const fields = Object.keys(profileLimits) as Array<ProfileField>

function Account() {
  const t = useT()
  const router = useRouter()
  const { profile, contexts, selected, unknownRequested } =
    Route.useLoaderData()
  const { user } = Route.useRouteContext()
  const [language, setLanguage] = useState(profile.language)
  const [invalid, setInvalid] = useState<Array<PropertyKey>>([])
  const [status, setStatus] = useState<"saved" | "failed" | "conflict">()
  const [busy, setBusy] = useState(false)

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const input = Object.fromEntries(
      fields.map((field) => [field, form.get(field)])
    )
    const parsed = profileSchema.safeParse({ ...input, language })
    setStatus(undefined)
    if (!parsed.success) {
      setInvalid(parsed.error.issues.map((issue) => issue.path[0]))
      return
    }
    setInvalid([])
    setBusy(true)
    try {
      await saveProfile({
        data: { ...parsed.data, version: profile.version },
      })
      await router.invalidate()
      setStatus("saved")
    } catch (error) {
      setStatus(
        error instanceof OrganizerRequestError && error.status === 409
          ? "conflict"
          : "failed"
      )
    } finally {
      setBusy(false)
    }
  }

  async function signOut() {
    setBusy(true)
    setStatus(undefined)
    try {
      if (!(await signOutWeb())) setStatus("failed")
    } catch {
      setStatus("failed")
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="flex max-w-2xl flex-col gap-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="font-heading text-4xl font-semibold">
          {t("account.title")}
        </h1>
        <Button variant="outline" onClick={signOut} disabled={busy}>
          {t("auth.signOut")}
        </Button>
      </header>
      {contexts ? (
        <OrganizerSwitcher
          contexts={contexts}
          selected={selected}
          unknownRequested={unknownRequested}
        />
      ) : (
        <p role="alert" className="text-sm text-destructive">
          {t("organizers.loadFailed")}
        </p>
      )}
      <h2 className="font-heading text-2xl font-semibold">
        {t("account.billing")}
      </h2>
      {(!profile.name || !profile.phone) && (
        <p className="text-sm text-muted-foreground">
          {t("account.incomplete")}
        </p>
      )}
      <form
        onSubmit={submit}
        noValidate
        className="flex flex-col items-start gap-5"
      >
        <FieldGroup className="grid sm:grid-cols-2">
          <Field>
            <FieldLabel htmlFor="profile-email">{t("auth.email")}</FieldLabel>
            <Input id="profile-email" value={user.email} readOnly />
          </Field>
          {fields.map((field) => {
            const failed = invalid.includes(field)
            const id = `profile-${field}`
            return (
              <Field key={field} data-invalid={failed}>
                <FieldLabel htmlFor={id}>{t(`account.${field}`)}</FieldLabel>
                <Input
                  id={id}
                  name={field}
                  defaultValue={profile[field]}
                  maxLength={profileLimits[field]}
                  type={field === "phone" ? "tel" : "text"}
                  inputMode={field === "postalCode" ? "numeric" : undefined}
                  required={field === "name" || field === "phone"}
                  aria-invalid={failed}
                  aria-describedby={failed ? `${id}-error` : undefined}
                />
                {failed && (
                  <FieldError id={`${id}-error`}>
                    {t(
                      field === "postalCode"
                        ? "account.postalInvalid"
                        : "account.invalid"
                    )}
                  </FieldError>
                )}
              </Field>
            )
          })}
          <Field>
            <FieldLabel htmlFor="profile-language">
              {t("site.language")}
            </FieldLabel>
            <Select
              value={language}
              onValueChange={(value) => value && setLanguage(value)}
              items={languages.map(({ code, label }) => ({
                value: code,
                label,
              }))}
            >
              <SelectTrigger id="profile-language">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectGroup>
                  {languages.map(({ code, label }) => (
                    <SelectItem key={code} value={code} lang={code}>
                      {label}
                    </SelectItem>
                  ))}
                </SelectGroup>
              </SelectContent>
            </Select>
          </Field>
        </FieldGroup>
        <Button type="submit" disabled={busy}>
          {t(busy ? "auth.busy" : "account.save")}
        </Button>
        {status === "saved" && (
          <p role="status" className="text-sm">
            {t("account.saved")}
          </p>
        )}
        {status === "failed" && (
          <p role="alert" className="text-sm text-destructive">
            {t("auth.failed")}
          </p>
        )}
        {status === "conflict" && (
          <p role="alert" className="text-sm text-destructive">
            {t("account.conflict")}
          </p>
        )}
      </form>
    </section>
  )
}
