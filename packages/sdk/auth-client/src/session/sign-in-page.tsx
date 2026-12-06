import { useState } from "react"
import type { FormEvent } from "react"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@workspace/ui/components/collapsible"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"

import { SessionError, useSession } from "./session"
import type { SessionMessageKey } from "./messages"

/**
 * The sign-in screen: email, password and, under "Server settings", the
 * server address. It also shows what to do when the server can't be reached
 * or this version is too old.
 */
export function SignInPage({ onSignedIn }: { onSignedIn?: () => void }) {
  const session = useSession()
  const { t, appName } = session

  if (session.status === "loading") {
    return (
      <Shell title={t("session.title", { app: appName })}>
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner /> {t("session.loading")}
        </p>
      </Shell>
    )
  }
  if (session.status === "outdated") {
    return (
      <Shell title={t("session.update", { app: appName })}>
        <p className="text-sm text-muted-foreground">
          {t("session.updateHint", { app: appName })}
        </p>
      </Shell>
    )
  }
  return <SignInForm onSignedIn={onSignedIn} />
}

function SignInForm({ onSignedIn }: { onSignedIn?: () => void }) {
  const session = useSession()
  const { t, appName } = session
  const [email, setEmail] = useState("")
  const [password, setPassword] = useState("")
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<SessionMessageKey | null>(null)
  const [address, setAddress] = useState(session.serverUrl)
  const [addressError, setAddressError] = useState<SessionMessageKey | null>(
    null
  )
  const unreachable = (failure ?? session.problem) === "session.unreachable"
  const shown = failure ?? session.problem

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setFailure(null)
    try {
      await session.signIn(email.trim(), password)
      onSignedIn?.()
    } catch (error) {
      setFailure(error instanceof SessionError ? error.key : "session.failed")
    } finally {
      setBusy(false)
    }
  }

  async function saveAddress() {
    if (busy) return
    setBusy(true)
    setAddressError(null)
    try {
      await session.saveServerUrl(address)
    } catch (error) {
      setAddressError(
        error instanceof SessionError ? error.key : "session.failed"
      )
    } finally {
      setBusy(false)
    }
  }

  return (
    <Shell
      title={t("session.title", { app: appName })}
      intro={t(
        session.browserSignIn ? "session.browserIntro" : "session.intro"
      )}
    >
      <form onSubmit={submit} className="flex flex-col gap-4">
        {session.browserLogoutPending && (
          <Alert role="alert">
            <AlertTitle>{t("session.browserLogoutPending")}</AlertTitle>
            <AlertDescription>
              <Button
                type="button"
                variant="outline"
                disabled={busy}
                onClick={async () => {
                  setBusy(true)
                  try {
                    await session.retryBrowserLogout()
                  } finally {
                    setBusy(false)
                  }
                }}
              >
                {t("session.retryBrowserLogout")}
              </Button>
            </AlertDescription>
          </Alert>
        )}
        {shown && (
          <Alert variant="destructive" role="alert">
            <AlertTitle>{t(shown)}</AlertTitle>
            {unreachable && (
              <AlertDescription>
                {t("session.unreachableHint")}
              </AlertDescription>
            )}
          </Alert>
        )}
        {!session.browserSignIn && (
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="session-email">
                {t("session.email")}
              </FieldLabel>
              <Input
                id="session-email"
                type="email"
                autoComplete="username"
                autoFocus
                required
                value={email}
                onChange={(event) => setEmail(event.target.value)}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="session-password">
                {t("session.password")}
              </FieldLabel>
              <Input
                id="session-password"
                type="password"
                autoComplete="current-password"
                required
                value={password}
                onChange={(event) => setPassword(event.target.value)}
              />
            </Field>
          </FieldGroup>
        )}
        <div className="flex gap-2">
          <Button type="submit" disabled={busy} className="flex-1">
            {busy ? (
              <>
                <Spinner /> {t("session.signingIn")}
              </>
            ) : (
              t("session.signIn")
            )}
          </Button>
          {unreachable && (
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              onClick={session.retry}
            >
              {t("session.retry")}
            </Button>
          )}
        </div>
      </form>
      <Collapsible className="mt-4">
        <CollapsibleTrigger className="cursor-pointer text-sm text-muted-foreground underline-offset-4 hover:underline">
          {t("session.serverSettings")}
        </CollapsibleTrigger>
        <CollapsibleContent className="pt-3">
          <Field data-invalid={addressError ? true : undefined}>
            <FieldLabel htmlFor="session-server">
              {t("session.serverUrl")}
            </FieldLabel>
            <div className="flex gap-2">
              <Input
                id="session-server"
                inputMode="url"
                spellCheck={false}
                value={address}
                onChange={(event) => setAddress(event.target.value)}
              />
              <Button
                type="button"
                variant="outline"
                disabled={busy || address.trim() === session.serverUrl}
                onClick={() => void saveAddress()}
              >
                {t("session.retry")}
              </Button>
            </div>
            <FieldDescription>{t("session.serverUrlHint")}</FieldDescription>
            {addressError && <FieldError>{t(addressError)}</FieldError>}
          </Field>
        </CollapsibleContent>
      </Collapsible>
    </Shell>
  )
}

function Shell({
  title,
  intro,
  children,
}: {
  title: string
  intro?: string
  children: React.ReactNode
}) {
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center p-6">
      <Card className="w-full max-w-sm">
        <CardHeader>
          <CardTitle className="font-heading text-lg">{title}</CardTitle>
          {intro && <CardDescription>{intro}</CardDescription>}
        </CardHeader>
        <CardContent>{children}</CardContent>
      </Card>
    </div>
  )
}
