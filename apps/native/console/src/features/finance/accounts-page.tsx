import { Fragment, useId, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { IconCornerDownRight, IconDots, IconPlus } from "@tabler/icons-react"
import { Badge } from "@workspace/ui/components/badge"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Switch } from "@workspace/ui/components/switch"
import { TableCell, TableHead, TableRow } from "@workspace/ui/components/table"

import { useT } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import type {
  AccountDto,
  AccountInput,
  AccountType,
  NormalBalance,
} from "@workspace/api-client"
import { accountName, rupiah } from "./format"
import { accountsQuery, useFinanceMutation } from "./queries"
import {
  EmptyRow,
  FinanceDialog,
  FinancePage,
  FinanceSelect,
  FinanceTable,
} from "./ui"
import { toastError } from "@/lib/conflict"
import { useIsOwner } from "@/lib/role"

const types: Array<AccountType> = [
  "asset",
  "liability",
  "equity",
  "revenue",
  "expense",
]
const defaultNormal = (type: AccountType): NormalBalance =>
  type === "asset" || type === "expense" ? "debit" : "credit"

export function AccountsPage() {
  const t = useT()
  const isOwner = useIsOwner()
  const { data: accounts } = useSuspenseQuery(accountsQuery)
  const [dialog, setDialog] = useState<"add" | "bank" | AccountDto | null>(null)
  const [deleting, setDeleting] = useState<AccountDto | null>(null)
  const setActive = useFinanceMutation(
    ({ id, active }: { id: string; active: boolean }) =>
      api.setFinanceAccountActive(id, active)
  )
  const remove = useFinanceMutation(api.deleteFinanceAccount)

  function row(account: AccountDto) {
    return (
      <TableRow key={account.id}>
        <TableCell className="font-mono text-xs text-muted-foreground">
          {account.code}
        </TableCell>
        <TableCell>
          <div className="flex items-center gap-2">
            {account.parentId && (
              <IconCornerDownRight
                className="ml-3 size-4 text-muted-foreground"
                aria-hidden
              />
            )}
            <span className="font-medium">{account.name}</span>
            {account.role && (
              <Badge variant="secondary">{t("finance.systemAccount")}</Badge>
            )}
          </div>
        </TableCell>
        <TableCell>{t(`finance.normal.${account.normalBalance}`)}</TableCell>
        <TableCell>
          <Badge variant="outline">
            {t(account.active ? "finance.active" : "finance.inactive")}
          </Badge>
        </TableCell>
        <TableCell className="text-right tabular-nums">
          {rupiah(account.balanceSen, t)}
        </TableCell>
        <TableCell className="w-12 text-right">
          {isOwner && (
            <DropdownMenu>
              <DropdownMenuTrigger
                render={
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={t("common.actionsFor", { name: account.name })}
                  />
                }
              >
                <IconDots />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuGroup>
                  <DropdownMenuItem onClick={() => setDialog(account)}>
                    {t("common.edit")}
                  </DropdownMenuItem>
                  {!account.role && (
                    <DropdownMenuItem
                      disabled={setActive.isPending}
                      onClick={() =>
                        setActive.mutate(
                          { id: account.id, active: !account.active },
                          {
                            onError: (error) => toastError(error),
                          }
                        )
                      }
                    >
                      {t(
                        account.active
                          ? "finance.deactivate"
                          : "finance.activate"
                      )}
                    </DropdownMenuItem>
                  )}
                </DropdownMenuGroup>
                {!account.role && (
                  <>
                    <DropdownMenuSeparator />
                    <DropdownMenuGroup>
                      <DropdownMenuItem
                        variant="destructive"
                        disabled={account.hasChildren || account.hasPostings}
                        onClick={() => setDeleting(account)}
                      >
                        {t("common.delete")}
                      </DropdownMenuItem>
                    </DropdownMenuGroup>
                  </>
                )}
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </TableCell>
      </TableRow>
    )
  }

  return (
    <FinancePage
      title={t("nav.account")}
      actions={
        isOwner && (
          <>
            <Button variant="outline" onClick={() => setDialog("bank")}>
              {t("finance.addBank")}
            </Button>
            <Button onClick={() => setDialog("add")}>
              <IconPlus data-icon="inline-start" />
              {t("finance.addAccount")}
            </Button>
          </>
        )
      }
    >
      <FinanceTable
        headings={[
          t("finance.code"),
          t("finance.account"),
          t("finance.normalBalance"),
          t("common.status"),
          { label: t("finance.balance"), numeric: true },
          "",
        ]}
      >
        {accounts.length === 0 && (
          <EmptyRow columns={6}>{t("finance.emptyAccounts")}</EmptyRow>
        )}
        {types.map((type) => {
          const group = accounts.filter(
            (account) => account.accountType === type
          )
          if (!group.length) return null
          return (
            <Fragment key={type}>
              <TableRow className="bg-muted/50">
                <TableHead colSpan={6} className="h-8 font-medium">
                  {t(`finance.type.${type}`)}
                </TableHead>
              </TableRow>
              {group
                .filter((account) => account.parentId === null)
                .map((account) => (
                  <Fragment key={account.id}>
                    {row(account)}
                    {group
                      .filter((child) => child.parentId === account.id)
                      .map(row)}
                  </Fragment>
                ))}
            </Fragment>
          )
        })}
      </FinanceTable>
      {dialog === "bank" && <BankAccountDialog close={() => setDialog(null)} />}
      {dialog && dialog !== "bank" && (
        <AccountDialog
          account={dialog === "add" ? null : dialog}
          accounts={accounts}
          close={() => setDialog(null)}
        />
      )}
      {deleting && (
        <FinanceDialog
          title={t("finance.deleteAccount")}
          description={t("common.deleteNamed", { name: accountName(deleting) })}
          action={t("common.delete")}
          busy={remove.isPending}
          destructive
          close={() => setDeleting(null)}
          submit={() =>
            remove.mutate(deleting.id, {
              onSuccess: () => setDeleting(null),
              onError: (error) => toastError(error),
            })
          }
        />
      )}
    </FinancePage>
  )
}

function AccountDialog({
  account,
  accounts,
  close,
}: {
  account: AccountDto | null
  accounts: Array<AccountDto>
  close: () => void
}) {
  const t = useT()
  const id = useId()
  const [input, setInput] = useState<AccountInput>(() => ({
    code: account?.code ?? "",
    name: account?.name ?? "",
    accountType: account?.accountType ?? "asset",
    normalBalance:
      account && account.normalBalance !== defaultNormal(account.accountType)
        ? account.normalBalance
        : null,
    parentId: account?.parentId ?? null,
    cashBank: account?.cashBank ?? false,
  }))
  const save = useFinanceMutation((value: AccountInput) =>
    account
      ? api.updateFinanceAccount(account.id, {
          ...value,
          expectedVersion: account.version,
        })
      : api.addFinanceAccount(value)
  )
  // Same rules as the backend: no system account (but Bank) and no account
  // with its own postings can become a parent.
  const topLevel = accounts.filter(
    (a) =>
      a.id !== account?.id &&
      a.accountType === input.accountType &&
      !a.parentId &&
      (!a.role || a.role === "bank") &&
      (a.hasChildren || !a.hasPostings)
  )
  const system = !!account?.role
  const update = (change: Partial<AccountInput>) =>
    setInput((value) => ({ ...value, ...change }))
  const lockedType =
    !!account?.hasChildren || !!account?.hasPostings || !!account?.role
  return (
    <FinanceDialog
      title={t(account ? "finance.editAccount" : "finance.addAccount")}
      action={t(account ? "common.save" : "common.create")}
      busy={save.isPending}
      disabled={!input.code.trim() || !input.name.trim()}
      close={close}
      submit={() =>
        save.mutate(input, {
          onSuccess: close,
          onError: (error) => toastError(error),
        })
      }
    >
      <FieldGroup className="gap-3">
        <Field>
          <FieldLabel htmlFor={`${id}-code`}>{t("finance.code")}</FieldLabel>
          <Input
            id={`${id}-code`}
            value={input.code}
            maxLength={20}
            onChange={(event) => update({ code: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-name`}>{t("common.name")}</FieldLabel>
          <Input
            id={`${id}-name`}
            value={input.name}
            maxLength={80}
            onChange={(event) => update({ name: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-type`}>
            {t("finance.accountType")}
          </FieldLabel>
          <FinanceSelect
            id={`${id}-type`}
            label={t("finance.accountType")}
            value={input.accountType}
            items={types.map((value) => ({
              value,
              label: t(`finance.type.${value}`),
            }))}
            disabled={lockedType || save.isPending}
            onChange={(value) =>
              value &&
              update({
                accountType: value,
                parentId: null,
                cashBank: value === "asset" && input.cashBank,
              })
            }
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-normal`}>
            {t("finance.normalBalance")}
          </FieldLabel>
          <FinanceSelect<NormalBalance | "default">
            id={`${id}-normal`}
            label={t("finance.normalBalance")}
            value={input.normalBalance ?? "default"}
            items={[
              {
                value: "default",
                label: t("finance.defaultNormal", {
                  balance: t(
                    `finance.normal.${defaultNormal(input.accountType)}`
                  ),
                }),
              },
              { value: "debit", label: t("finance.normal.debit") },
              { value: "credit", label: t("finance.normal.credit") },
            ]}
            onChange={(value) =>
              update({ normalBalance: value === "default" ? null : value })
            }
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-parent`}>
            {t("finance.parent")}
          </FieldLabel>
          <FinanceSelect
            id={`${id}-parent`}
            label={t("finance.parent")}
            value={input.parentId ?? "none"}
            items={[
              { value: "none", label: t("finance.noParent") },
              ...topLevel.map((parent) => ({
                value: parent.id,
                label: accountName(parent),
              })),
            ]}
            disabled={account?.hasChildren || system}
            onChange={(value) =>
              update({ parentId: value === "none" ? null : value })
            }
          />
        </Field>
        {input.accountType === "asset" && (
          <Field orientation="horizontal">
            <Switch
              id={`${id}-cash`}
              checked={input.cashBank}
              disabled={system}
              onCheckedChange={(cashBank) => update({ cashBank })}
            />
            <FieldLabel htmlFor={`${id}-cash`}>
              {t("finance.cashBank")}
            </FieldLabel>
          </Field>
        )}
      </FieldGroup>
    </FinanceDialog>
  )
}

export function BankAccountDialog({ close }: { close: () => void }) {
  const t = useT()
  const id = useId()
  const [name, setName] = useState("")
  const create = useFinanceMutation(api.addFinanceBankAccount)
  return (
    <FinanceDialog
      title={t("finance.addBank")}
      description={t("finance.bankDescription")}
      action={t("common.create")}
      busy={create.isPending}
      disabled={!name.trim()}
      close={close}
      submit={() =>
        create.mutate(name, {
          onSuccess: close,
          onError: (error) => toastError(error),
        })
      }
    >
      <Field>
        <FieldLabel htmlFor={id}>{t("finance.bankName")}</FieldLabel>
        <Input
          id={id}
          value={name}
          maxLength={80}
          onChange={(event) => setName(event.target.value)}
        />
      </Field>
    </FinanceDialog>
  )
}
