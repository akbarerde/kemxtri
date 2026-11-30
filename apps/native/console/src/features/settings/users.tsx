import { useState } from "react"
import type { FormEvent } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, useServerMutation } from "@workspace/api-client"
import type { Role, UserDto } from "@workspace/api-client"
import { useSession } from "@workspace/session"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"

import { SalesSelect } from "@/features/sales/select-field"
import { toastError } from "@/lib/conflict"
import { useT } from "@/lib/i18n"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"
import { SettingsSection } from "./settings-section"

const usersQuery = {
  queryKey: ["users"],
  queryFn: () => api.listUsers(),
  networkMode: "always",
} as const

/** Settings → Users (Owners): who can sign in, their role, invitations. */
export function UsersSection() {
  const t = useT()
  const { data, error } = useQuery(usersQuery)
  return (
    <SettingsSection
      id="users"
      title={t("users.title")}
      description={t("users.description")}
    >
      <InviteForm />
      {data ? (
        data.map((user) => <UserRow key={user.id} user={user} />)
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

function useUsersMutation<TVars>(fn: (vars: TVars) => Promise<UserDto>) {
  const client = useQueryClient()
  return useServerMutation(fn, {
    onSuccess: () => client.invalidateQueries({ queryKey: ["users"] }),
  })
}

function InviteForm() {
  const t = useT()
  const [email, setEmail] = useState("")
  const [name, setName] = useState("")
  const [role, setRole] = useState<Role>("staff")
  const invite = useUsersMutation(
    (vars: { email: string; name: string; role: Role }) =>
      api.inviteUser(vars.email, vars.name, vars.role)
  )
  const roles = roleItems(t)

  function submit(event: FormEvent) {
    event.preventDefault()
    if (invite.isPending) return
    invite.mutate(
      { email, name, role },
      {
        onSuccess: (user) => {
          toast.success(t("users.invited", { email: user.email }))
          setEmail("")
          setName("")
        },
      }
    )
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4 p-5">
      <FieldGroup className="grid gap-4 sm:grid-cols-[1fr_1fr_10rem]">
        <Field data-invalid={!!fieldError(invite.error, "email")}>
          <FieldLabel htmlFor="user-email">{t("session.email")}</FieldLabel>
          <Input
            id="user-email"
            type="email"
            required
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
          {fieldError(invite.error, "email") && (
            <FieldError>{fieldError(invite.error, "email")}</FieldError>
          )}
        </Field>
        <Field data-invalid={!!fieldError(invite.error, "name")}>
          <FieldLabel htmlFor="user-name">{t("common.name")}</FieldLabel>
          <Input
            id="user-name"
            required
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          {fieldError(invite.error, "name") && (
            <FieldError>{fieldError(invite.error, "name")}</FieldError>
          )}
        </Field>
        <Field>
          <FieldLabel htmlFor="user-role">{t("users.role")}</FieldLabel>
          <SalesSelect
            id="user-role"
            label={t("users.role")}
            value={role}
            items={roles}
            onChange={setRole}
          />
        </Field>
      </FieldGroup>
      {invite.error &&
        !fieldError(invite.error, "email") &&
        !fieldError(invite.error, "name") && (
          <p role="alert" className="text-sm text-destructive">
            {commandErrorMessage(invite.error)}
          </p>
        )}
      <div className="flex justify-end">
        <Button type="submit" disabled={invite.isPending}>
          {invite.isPending && <Spinner data-icon="inline-start" />}
          {t("users.invite")}
        </Button>
      </div>
    </form>
  )
}

function roleItems(t: ReturnType<typeof useT>) {
  return [
    { value: "owner" as const, label: t("user.role.owner") },
    { value: "staff" as const, label: t("user.role.staff") },
  ]
}

function UserRow({ user }: { user: UserDto }) {
  const t = useT()
  const { user: me } = useSession()
  const setRole = useUsersMutation((role: Role) =>
    api.setUserRole(user.id, role)
  )
  const setDisabled = useUsersMutation((disabled: boolean) =>
    api.setUserDisabled(user.id, disabled)
  )
  const busy = setRole.isPending || setDisabled.isPending
  const self = me?.userId === user.id

  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:justify-between sm:gap-8">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="flex items-center gap-2 text-sm font-medium">
          {user.name}
          {self && <Badge variant="outline">{t("users.you")}</Badge>}
          {user.invited && (
            <Badge variant="secondary">{t("users.pending")}</Badge>
          )}
          {user.disabled && (
            <Badge variant="destructive">{t("users.disabled")}</Badge>
          )}
        </span>
        <span className="truncate text-sm text-muted-foreground">
          {user.email}
        </span>
      </div>
      <div className="flex items-center gap-2">
        <SalesSelect
          label={t("users.role")}
          value={user.role}
          items={roleItems(t)}
          disabled={busy}
          onChange={(role) =>
            role !== user.role && setRole.mutate(role, { onError: toastError })
          }
          className="w-32"
        />
        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() =>
            setDisabled.mutate(!user.disabled, { onError: toastError })
          }
        >
          {user.disabled ? t("users.enable") : t("users.disable")}
        </Button>
      </div>
    </div>
  )
}
