import { useState } from "react"
import { Link, useNavigate } from "@tanstack/react-router"
import { IconBrandGoogle } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { authClient, safeNext } from "@/lib/auth-client"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n/en"
import type { FormEvent, ReactNode } from "react"

type Mode = "signIn" | "signUp" | "forgot" | "reset" | "verify"

const submitLabel: Record<Mode, MessageKey> = {
  signIn: "site.signIn",
  signUp: "site.signUp",
  forgot: "auth.sendReset",
  reset: "auth.savePassword",
  verify: "auth.sendVerify",
}

type Failure = { status: number; code?: string }

function errorKey(error: Failure): MessageKey {
  if (error.status === 429) return "auth.rateLimit"
  if (error.code === "EMAIL_NOT_VERIFIED") return "auth.notVerified"
  if (error.code === "INVALID_EMAIL_OR_PASSWORD") return "auth.credentials"
  if (error.code === "INVALID_TOKEN" || error.code === "TOKEN_EXPIRED")
    return "auth.invalidLink"
  if (error.code === "PASSWORD_TOO_SHORT") return "auth.passwordHint"
  return "auth.failed"
}

export function AuthPage({
  title,
  description,
  children,
}: {
  title: MessageKey
  description?: MessageKey
  children: ReactNode
}) {
  const t = useT()
  return (
    <section className="mx-auto flex w-full max-w-sm flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold text-balance">
          {t(title)}
        </h1>
        {description && (
          <p className="text-muted-foreground">{t(description)}</p>
        )}
      </header>
      {children}
    </section>
  )
}

export function AuthForm({
  mode,
  token,
  google,
  next,
  initialError,
}: {
  mode: Mode
  token?: string
  google?: boolean
  next?: string
  initialError?: MessageKey
}) {
  const t = useT()
  const navigate = useNavigate()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<MessageKey>()
  const [sent, setSent] = useState<MessageKey>()
  const to = safeNext(next)
  const password = mode === "signIn" || mode === "signUp" || mode === "reset"

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const email = String(form.get("email") ?? "").trim()
    const value = String(form.get("password") ?? "")
    setBusy(true)
    setError(undefined)
    try {
      if (mode === "signIn") {
        const result = await authClient.signIn.email({
          email,
          password: value,
          callbackURL: to,
        })
        if (result.error) setError(errorKey(result.error))
        else window.location.assign(to)
      } else if (mode === "signUp") {
        const result = await authClient.signUp.email({
          name: String(form.get("name") ?? "").trim(),
          email,
          password: value,
          callbackURL: "/verify-email",
        })
        if (result.error) setError(errorKey(result.error))
        else await navigate({ to: "/verify-email" })
      } else if (mode === "forgot") {
        const result = await authClient.requestPasswordReset({
          email,
          redirectTo: "/reset-password",
        })
        if (result.error) setError(errorKey(result.error))
        else setSent("auth.resetSent")
      } else if (mode === "verify") {
        const result = await authClient.sendVerificationEmail({
          email,
          callbackURL: "/verify-email",
        })
        if (result.error) setError(errorKey(result.error))
        else setSent("auth.verifySent")
      } else if (token) {
        const result = await authClient.resetPassword({
          newPassword: value,
          token,
        })
        if (result.error) setError(errorKey(result.error))
        else await navigate({ to: "/sign-in", search: { reset: true } })
      }
    } catch {
      setError("auth.failed")
    } finally {
      setBusy(false)
    }
  }

  async function googleSignIn() {
    setBusy(true)
    setError(undefined)
    try {
      const result = await authClient.signIn.social({
        provider: "google",
        callbackURL: to,
        errorCallbackURL: "/sign-in?error=google",
      })
      if (result.error) setError(errorKey(result.error))
    } catch {
      setError("auth.googleError")
    } finally {
      setBusy(false)
    }
  }

  const message = error ?? initialError
  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <FieldGroup>
        {mode === "signUp" && (
          <Field>
            <FieldLabel htmlFor="auth-name">{t("auth.name")}</FieldLabel>
            <Input
              id="auth-name"
              name="name"
              autoComplete="name"
              maxLength={80}
              required
            />
          </Field>
        )}
        {mode !== "reset" && (
          <Field>
            <FieldLabel htmlFor="auth-email">{t("auth.email")}</FieldLabel>
            <Input
              id="auth-email"
              type="email"
              name="email"
              autoComplete="email"
              maxLength={80}
              required
            />
          </Field>
        )}
        {password && (
          <Field>
            <FieldLabel htmlFor="auth-password">
              {t(mode === "reset" ? "auth.newPassword" : "auth.password")}
            </FieldLabel>
            <Input
              id="auth-password"
              type="password"
              name="password"
              autoComplete={
                mode === "signIn" ? "current-password" : "new-password"
              }
              minLength={mode === "signIn" ? undefined : 8}
              aria-describedby={mode === "signIn" ? undefined : "password-help"}
              maxLength={128}
              required
            />
            {mode !== "signIn" && (
              <FieldDescription id="password-help">
                {t("auth.passwordHint")}
              </FieldDescription>
            )}
          </Field>
        )}
      </FieldGroup>
      {message && (
        <p role="alert" className="text-sm text-destructive">
          {t(message)}
        </p>
      )}
      {error === "auth.notVerified" && (
        <Link to="/verify-email" className="text-sm underline">
          {t("auth.verify")}
        </Link>
      )}
      {sent && (
        <p role="status" className="text-sm">
          {t(sent)}
        </p>
      )}
      <Button type="submit" disabled={busy}>
        {t(busy ? "auth.busy" : submitLabel[mode])}
      </Button>
      {google && (
        <Button
          type="button"
          variant="outline"
          onClick={googleSignIn}
          disabled={busy}
        >
          <IconBrandGoogle data-icon="inline-start" aria-hidden="true" />
          {t("auth.google")}
        </Button>
      )}
    </form>
  )
}
