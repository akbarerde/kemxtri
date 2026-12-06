import { useEffect, useId, useState } from "react"
import type { FormEvent } from "react"
import {
  activateWebAccount,
  googleActivationPath,
  noteUserActivity,
  oidcLoginUrl,
  readAuthOptions,
  readWebUser,
  showSignInFailure,
  signOutWeb,
  watchUserActivity,
  withoutSignInFailure,
} from "../index"
import type { AuthOptions, WebUser } from "../index"
import { Button, buttonVariants } from "@kemxtri/ui/components/button"
import { Input } from "@kemxtri/ui/components/input"

const copy = {
  en: {
    signIn: "Sign in, register or recover access",
    signOut: "Sign out",
    activation: "Activate an existing account",
    email: "Previous email",
    password: "Previous password",
    google: "Activate with your linked Google account",
    recovery: "Recovery code from KEMXTRI",
    continue: "Continue",
    returning:
      "Used KEMXTRI before? Activate your existing account first, especially if your email has changed.",
    failed:
      "Couldn't continue. Check your account proof or try signing in again. If your existing account still can't be activated, ask KEMXTRI support for a recovery code.",
    signOutFailed: "Couldn't sign out. Try again.",
  },
  id: {
    signIn: "Masuk, daftar, atau pulihkan akses",
    signOut: "Keluar",
    activation: "Aktifkan akun lama",
    email: "Email lama",
    password: "Kata sandi lama",
    google: "Aktifkan dengan akun Google yang telah tertaut",
    recovery: "Kode pemulihan dari KEMXTRI",
    continue: "Lanjutkan",
    returning:
      "Pernah memakai KEMXTRI? Aktifkan akun lama terlebih dahulu, terutama jika email Anda sudah berganti.",
    failed:
      "Gagal melanjutkan. Periksa bukti akun atau coba masuk kembali. Jika akun lama tetap tidak bisa diaktifkan, minta kode pemulihan ke tim dukungan KEMXTRI.",
    signOutFailed: "Gagal keluar. Coba lagi.",
  },
} as const

type Language = keyof typeof copy

export function OidcSignIn({
  google,
  language = "id",
  failed = false,
  showActivation = false,
  next,
}: {
  google: boolean
  language?: Language
  failed?: boolean
  showActivation?: boolean
  /** A plain path on this site to open after sign-in. */
  next?: string
}) {
  const t = copy[language]
  const fields = useId()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState(failed)

  async function activate(
    event: FormEvent<HTMLFormElement>,
    method: "password" | "recovery"
  ) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    setBusy(true)
    setError(false)
    const input =
      method === "password"
        ? {
            method,
            email: String(form.get("email") ?? "").trim(),
            password: String(form.get("password") ?? ""),
          }
        : { method, code: String(form.get("code") ?? "").trim() }
    const redirected = await activateWebAccount(input, next).catch(() => false)
    setError(!redirected)
    setBusy(false)
  }

  return (
    <div className="flex w-full max-w-sm flex-col items-start gap-3">
      <a href={oidcLoginUrl(next)} className={buttonVariants()}>
        {t.signIn}
      </a>
      <p className="text-sm text-muted-foreground">{t.returning}</p>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {t.failed}
        </p>
      )}
      <details className="w-full" open={error || showActivation || undefined}>
        <summary className="cursor-pointer text-sm underline underline-offset-4">
          {t.activation}
        </summary>
        <form
          className="mt-3 flex flex-col gap-2"
          onSubmit={(event) => void activate(event, "password")}
        >
          <label htmlFor={`${fields}-email`} className="text-sm">
            {t.email}
          </label>
          <Input
            id={`${fields}-email`}
            name="email"
            type="email"
            autoComplete="username"
            required
          />
          <label htmlFor={`${fields}-password`} className="text-sm">
            {t.password}
          </label>
          <Input
            id={`${fields}-password`}
            name="password"
            type="password"
            autoComplete="current-password"
            required
          />
          <Button type="submit" disabled={busy} variant="outline">
            {t.continue}
          </Button>
        </form>
        {google && (
          <a
            href={googleActivationPath}
            className="mt-3 inline-block text-sm underline"
          >
            {t.google}
          </a>
        )}
        <form
          className="mt-3 flex flex-col gap-2 border-t pt-3"
          onSubmit={(event) => void activate(event, "recovery")}
        >
          <label htmlFor={`${fields}-code`} className="text-sm">
            {t.recovery}
          </label>
          <Input
            id={`${fields}-code`}
            name="code"
            autoComplete="one-time-code"
            required
          />
          <Button type="submit" disabled={busy} variant="outline">
            {t.continue}
          </Button>
        </form>
      </details>
    </div>
  )
}

export function WebAccount({
  language = "id",
  trackActivity = false,
}: {
  language?: Language
  trackActivity?: boolean
}) {
  const [options, setOptions] = useState<AuthOptions | null>(null)
  const [user, setUser] = useState<WebUser | null>(null)
  const [problem, setProblem] = useState(false)
  const [signOutFailed, setSignOutFailed] = useState(false)
  useEffect(() => {
    const controller = new AbortController()
    void Promise.all([readAuthOptions(), readWebUser(controller.signal)])
      .then(([available, currentUser]) => {
        if (controller.signal.aborted) return
        setOptions(available)
        setUser(currentUser)
        setProblem(
          showSignInFailure(Boolean(currentUser), window.location.search)
        )
        if (currentUser) {
          // An old callback link: drop its failure marker so a refresh stays clean.
          const clean = withoutSignInFailure(window.location.href)
          if (clean) window.history.replaceState(null, "", clean)
        }
      })
      .catch(() => undefined)
    return () => controller.abort()
  }, [])
  useEffect(() => {
    if (!user || !trackActivity) return
    return watchUserActivity(() => {
      void noteUserActivity()
        .then((response) => {
          if (response.status === 401) setUser(null)
        })
        .catch(() => undefined)
    })
  }, [trackActivity, user])
  if (user) {
    return (
      <div className="flex items-center gap-3 text-sm">
        <span>{user.name}</span>
        <Button
          variant="outline"
          onClick={() =>
            void signOutWeb()
              .then((success) => setSignOutFailed(!success))
              .catch(() => setSignOutFailed(true))
          }
        >
          {copy[language].signOut}
        </Button>
        {signOutFailed && <p role="alert">{copy[language].signOutFailed}</p>}
      </div>
    )
  }
  return options?.oidc ? (
    <OidcSignIn google={options.google} language={language} failed={problem} />
  ) : null
}
