import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import { Switch } from "@workspace/ui/components/switch"

import { SettingsSection } from "@/features/settings/settings-section"
import { useT } from "@/lib/i18n"
import { describe, isMessageKey } from "@/lib/i18n/describe"
import { commands } from "@/lib/ipc/bindings"
import type {
  PortalSettingsDto_Serialize,
  PortalSettingsInput_Deserialize,
} from "@/lib/ipc/bindings"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"
import { portalSettingsQuery, usePortalSyncEvents } from "./queries"

export function PortalSection() {
  const t = useT()
  const { data, error } = useQuery(portalSettingsQuery)
  usePortalSyncEvents()
  return (
    <SettingsSection
      id="portal"
      title={t("portal.title")}
      description={t("portal.settingsDescription")}
    >
      {data ? (
        <PortalSettingsForm
          key={JSON.stringify([data.serverUrl, data.enabled, data.hasToken])}
          settings={data}
        />
      ) : (
        <div className="p-5 text-sm">
          {error ? (
            <p role="alert" className="text-destructive">
              {commandErrorMessage(error)}
            </p>
          ) : (
            <Spinner />
          )}
        </div>
      )}
    </SettingsSection>
  )
}

function PortalSettingsForm({
  settings,
}: {
  settings: PortalSettingsDto_Serialize
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const [serverUrl, setServerUrl] = useState(settings.serverUrl)
  const [token, setToken] = useState("")
  const [enabled, setEnabled] = useState(settings.enabled)
  const [testedStatus, setTestedStatus] = useState("")
  const statusStamp = JSON.stringify([settings.lastSyncMs, settings.lastError])
  const dirty =
    serverUrl.trim() !== settings.serverUrl ||
    token.trim() !== "" ||
    enabled !== settings.enabled
  const input: PortalSettingsInput_Deserialize = {
    serverUrl,
    token: token.trim() || null,
    enabled,
  }

  const test = useMutation({
    mutationFn: (values: PortalSettingsInput_Deserialize) =>
      commands.testPortalConnection(values),
  })
  const sync = useMutation({
    mutationFn: () => commands.syncPortalNow(),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["portal"] }),
  })
  const save = useMutation({
    mutationFn: (values: PortalSettingsInput_Deserialize) =>
      commands.savePortalSettings(values),
    onSuccess: (saved) => {
      setServerUrl(saved.serverUrl)
      setToken("")
      test.reset()
      sync.reset()
      queryClient.setQueryData(portalSettingsQuery.queryKey, saved)
      void queryClient.invalidateQueries({
        queryKey: portalSettingsQuery.queryKey,
      })
    },
  })
  const busy = test.isPending || sync.isPending || save.isPending
  const error = save.error ?? test.error ?? sync.error
  const urlError = fieldError(error, "serverUrl")
  const tokenError = fieldError(error, "token")
  const result = testedStatus === statusStamp ? test.data : undefined
  const reason =
    settings.lastError && isMessageKey(settings.lastError)
      ? t(settings.lastError)
      : t("error.portal.syncFailed")

  let status = t("portal.waitingForSync")
  if (result) {
    status = result.ok
      ? t("portal.connected")
      : t("portal.notConnected", {
          reason: result.error ? describe(result.error, t) : reason,
        })
  } else if (!settings.enabled) {
    status = t("portal.syncOff")
  } else if (settings.lastError) {
    status = t("portal.notConnected", { reason })
  } else if (settings.lastSyncMs !== null) {
    status = t("portal.connectedSince", {
      time: t.dateTime(settings.lastSyncMs),
    })
  }

  return (
    <form
      className="flex flex-col gap-4 p-5"
      onSubmit={(event) => {
        event.preventDefault()
        if (!busy && dirty) save.mutate(input)
      }}
    >
      <FieldGroup className="grid gap-4 sm:grid-cols-2">
        <Field data-invalid={!!urlError}>
          <FieldLabel htmlFor="portal-server-url">
            {t("portal.serverUrl")}
          </FieldLabel>
          <Input
            id="portal-server-url"
            type="url"
            value={serverUrl}
            disabled={busy}
            aria-invalid={!!urlError}
            aria-describedby={urlError ? "portal-url-error" : undefined}
            onChange={(event) => {
              setServerUrl(event.target.value)
              test.reset()
              save.reset()
            }}
          />
          {urlError && (
            <FieldError id="portal-url-error">{urlError}</FieldError>
          )}
        </Field>
        <Field data-invalid={!!tokenError}>
          <FieldLabel htmlFor="portal-token">{t("portal.token")}</FieldLabel>
          <Input
            id="portal-token"
            type="password"
            autoComplete="off"
            placeholder={settings.hasToken ? t("portal.tokenSaved") : undefined}
            value={token}
            disabled={busy}
            aria-invalid={!!tokenError}
            aria-describedby={tokenError ? "portal-token-error" : undefined}
            onChange={(event) => {
              setToken(event.target.value)
              test.reset()
              save.reset()
            }}
          />
          {tokenError && (
            <FieldError id="portal-token-error">{tokenError}</FieldError>
          )}
        </Field>
      </FieldGroup>
      <Field orientation="horizontal">
        <Switch
          id="portal-enabled"
          aria-labelledby="portal-enabled-label"
          checked={enabled}
          onCheckedChange={setEnabled}
          disabled={busy}
        />
        <FieldLabel id="portal-enabled-label" htmlFor="portal-enabled">
          {t("portal.enabled")}
        </FieldLabel>
      </Field>
      <p className="text-sm text-muted-foreground" role="status">
        {status}
      </p>
      {error && !urlError && !tokenError && (
        <p role="alert" className="text-sm text-destructive">
          {commandErrorMessage(error)}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={busy || !dirty}>
          {save.isPending && <Spinner data-icon="inline-start" />}
          {t("portal.saveSettings")}
        </Button>
        <Button
          type="button"
          variant="outline"
          disabled={
            busy || !serverUrl.trim() || (!token.trim() && !settings.hasToken)
          }
          onClick={() => {
            save.reset()
            sync.reset()
            setTestedStatus(statusStamp)
            test.mutate(input)
          }}
        >
          {test.isPending && <Spinner data-icon="inline-start" />}
          {t("portal.testConnection")}
        </Button>
        <Button
          type="button"
          variant="outline"
          disabled={busy || dirty || !settings.enabled}
          onClick={() => {
            test.reset()
            save.reset()
            sync.mutate()
          }}
        >
          {sync.isPending && <Spinner data-icon="inline-start" />}
          {t("portal.syncNow")}
        </Button>
      </div>
    </form>
  )
}
