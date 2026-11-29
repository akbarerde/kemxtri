import { useId } from "react"
import { useQuery } from "@tanstack/react-query"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldDescription,
  FieldLabel,
} from "@workspace/ui/components/field"

import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { accountName } from "./format"
import { cashBankQuery } from "./queries"
import { FinanceSelect } from "./ui"

export function usePaymentAccounts(selected: string | null, enabled = true) {
  const query = useQuery({ ...cashBankQuery, enabled })
  const accounts =
    query.data
      ?.map((row) => row.account)
      .filter((account) => !account.hasChildren) ?? []
  const accountId =
    selected === null
      ? (accounts.find((account) => account.role === "cash")?.id ?? null)
      : (accounts.find((account) => account.id === selected)?.id ?? null)
  return { query, accounts, accountId }
}

export function PaymentAccountField({
  label,
  picker,
  disabled,
  onChange,
}: {
  label: string
  picker: ReturnType<typeof usePaymentAccounts>
  disabled: boolean
  onChange: (value: string | null) => void
}) {
  const t = useT()
  const id = useId()
  const { query, accounts, accountId } = picker
  return (
    <Field className="sm:col-span-2">
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <FinanceSelect
        id={id}
        label={label}
        value={accountId}
        items={accounts.map((account) => ({
          value: account.id,
          label: accountName(account),
        }))}
        onChange={onChange}
        disabled={disabled || accounts.length === 0}
      />
      {query.isError && (
        <div className="flex flex-wrap items-center gap-2" role="alert">
          <FieldDescription>
            {commandErrorMessage(query.error)}
          </FieldDescription>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={() => void query.refetch()}
          >
            {t("finance.retry")}
          </Button>
        </div>
      )}
    </Field>
  )
}
