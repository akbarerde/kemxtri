import { useId, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { Link, useNavigate } from "@tanstack/react-router"
import { IconPlus } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Switch } from "@workspace/ui/components/switch"
import { TableCell, TableRow } from "@workspace/ui/components/table"
import { Textarea } from "@workspace/ui/components/textarea"

import { partnersQuery } from "@/features/partners/queries"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  AccountDto,
  ExpenseDto_Serialize as ExpenseDto,
  ExpenseInput,
  PartnerDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import {
  MAX_SEN,
  accountName,
  accountOptions,
  displayDate,
  localOffset,
  readScaled,
  rupiah,
  scaledInput,
  today,
} from "./format"
import {
  accountsQuery,
  expenseQuery,
  expensesQuery,
  useFinanceMutation,
} from "./queries"
import {
  AsyncButton,
  DatedAction,
  DocumentTitle,
  EmptyRow,
  FinanceDialog,
  FinancePage,
  FinanceSelect,
  FinanceTable,
  StatusBadge,
} from "./ui"

const isExpense = (account: AccountDto) =>
  account.active && !account.hasChildren && account.accountType === "expense"
const isCash = (account: AccountDto) =>
  account.active && !account.hasChildren && account.cashBank

export function ExpensesPage() {
  const t = useT()
  const navigate = useNavigate()
  const { data: expenses } = useSuspenseQuery(expensesQuery)
  const { data: accounts } = useSuspenseQuery(accountsQuery)
  const accountById = new Map(accounts.map((account) => [account.id, account]))
  const create = useFinanceMutation(() =>
    commands.createFinanceExpense(today(), localOffset())
  )
  return (
    <FinancePage
      title={t("nav.expense")}
      actions={
        <AsyncButton
          pending={create.isPending}
          onClick={() =>
            create.mutate(undefined, {
              onSuccess: (expense) =>
                void navigate({
                  to: "/expenses/$expenseId",
                  params: { expenseId: expense.id },
                }),
              onError: (error) => toast.error(commandErrorMessage(error)),
            })
          }
        >
          {!create.isPending && <IconPlus data-icon="inline-start" />}
          {t("finance.newExpense")}
        </AsyncButton>
      }
    >
      <FinanceTable
        headings={[
          t("finance.number"),
          t("finance.date"),
          t("finance.expenseAccount"),
          t("finance.supplier"),
          { label: t("finance.totalPaid"), numeric: true },
          t("common.status"),
        ]}
      >
        {expenses.length === 0 && (
          <EmptyRow columns={6}>{t("finance.emptyExpenses")}</EmptyRow>
        )}
        {expenses.map((expense) => {
          const account = expense.expenseAccountId
            ? accountById.get(expense.expenseAccountId)
            : null
          return (
            <TableRow key={expense.id}>
              <TableCell>
                <Link
                  to="/expenses/$expenseId"
                  params={{ expenseId: expense.id }}
                  className="font-mono font-medium underline-offset-4 hover:underline"
                >
                  {expense.number}
                </Link>
              </TableCell>
              <TableCell>{displayDate(expense.date, t)}</TableCell>
              <TableCell>{account ? accountName(account) : "—"}</TableCell>
              <TableCell>{expense.supplier?.name ?? "—"}</TableCell>
              <TableCell className="text-right tabular-nums">
                {rupiah(expense.totalSen, t)}
              </TableCell>
              <TableCell>
                <StatusBadge status={expense.status} />
              </TableCell>
            </TableRow>
          )
        })}
      </FinanceTable>
    </FinancePage>
  )
}

export function ExpensePage({ expenseId }: { expenseId: string }) {
  const { data: expense } = useSuspenseQuery(expenseQuery(expenseId))
  const { data: accounts } = useSuspenseQuery(accountsQuery)
  return (
    <ExpenseDocument key={expense.id} expense={expense} accounts={accounts} />
  )
}

function ExpenseDocument({
  expense,
  accounts,
}: {
  expense: ExpenseDto
  accounts: Array<AccountDto>
}) {
  const t = useT()
  const [confirm, setConfirm] = useState<"void" | null>(null)
  const voidExpense = useFinanceMutation((date: string) =>
    commands.voidFinanceExpense(expense.id, date, localOffset())
  )
  if (expense.status === "draft") {
    return <ExpenseDraft expense={expense} accounts={accounts} />
  }
  return (
    <FinancePage
      title={<DocumentTitle number={expense.number} status={expense.status} />}
      back={{ to: "/expenses", label: t("nav.expense") }}
      actions={
        expense.status === "posted" && (
          <Button variant="outline" onClick={() => setConfirm("void")}>
            {t("finance.void")}
          </Button>
        )
      }
    >
      <RecordedExpense expense={expense} accounts={accounts} />
      {confirm === "void" && (
        <DatedAction
          title={t("finance.voidTitle", { number: expense.number })}
          description={t("finance.voidExpenseQuestion")}
          action={t("finance.void")}
          busy={voidExpense.isPending}
          close={() => setConfirm(null)}
          submit={(date) =>
            voidExpense.mutate(date, {
              onSuccess: () => setConfirm(null),
              onError: (error) => toast.error(commandErrorMessage(error)),
            })
          }
        />
      )}
    </FinancePage>
  )
}

function ExpenseDraft({
  expense,
  accounts,
}: {
  expense: ExpenseDto
  accounts: Array<AccountDto>
}) {
  const t = useT()
  const id = useId()
  const navigate = useNavigate()
  const { data: suppliers } = useSuspenseQuery(partnersQuery("supplier"))
  const [confirm, setConfirm] = useState<"post" | "delete" | null>(null)
  const [date, setDate] = useState(expense.date)
  const [expenseAccountId, setExpenseAccountId] = useState(
    expense.expenseAccountId
  )
  const [paidFromId, setPaidFromId] = useState(expense.paidFromId)
  const [supplierId, setSupplierId] = useState(expense.supplier?.id ?? null)
  const [amount, setAmount] = useState(
    expense.amountSen === "0" ? "" : scaledInput(expense.amountSen, t)
  )
  const [vat, setVat] = useState(expense.vatBp !== null)
  const [rate, setRate] = useState(
    scaledInput(String(expense.vatBp ?? 1100), t)
  )
  const [reference, setReference] = useState(expense.reference)
  const [notes, setNotes] = useState(expense.notes)
  const save = useFinanceMutation((input: ExpenseInput) =>
    commands.saveFinanceExpense(expense.id, input, supplierId)
  )
  const post = useFinanceMutation((input: ExpenseInput) =>
    commands.postFinanceExpense(expense.id, input, supplierId, localOffset())
  )
  const remove = useFinanceMutation(() =>
    commands.deleteFinanceExpense(expense.id)
  )
  const busy = save.isPending || post.isPending || remove.isPending

  const amountSen = readScaled(amount, t)
  const rateBp = vat ? readScaled(rate, t) : "0"
  const badRate =
    vat && (!rate.trim() || rateBp === null || BigInt(rateBp) > 10_000n)
  const net = amountSen === null ? null : BigInt(amountSen)
  const tax =
    net === null || badRate || rateBp === null
      ? null
      : (net * BigInt(rateBp) + 5_000n) / 10_000n
  const total = net === null || tax === null ? null : net + tax
  const exceedsLimit = total !== null && total > MAX_SEN
  const invalidExpenseAccount =
    !!expenseAccountId &&
    !accounts.some(
      (account) => account.id === expenseAccountId && isExpense(account)
    )
  const invalidPaidFrom =
    !!paidFromId &&
    !accounts.some((account) => account.id === paidFromId && isCash(account))
  const invalidSupplier =
    !!supplierId &&
    !suppliers.some((supplier) => supplier.id === supplierId && supplier.active)
  const input: ExpenseInput | null =
    date &&
    amountSen !== null &&
    !badRate &&
    !exceedsLimit &&
    !invalidExpenseAccount &&
    !invalidPaidFrom &&
    !invalidSupplier
      ? {
          date,
          expenseAccountId,
          paidFromId,
          amountSen,
          vatBp: vat ? Number(rateBp) : null,
          reference,
          notes,
        }
      : null
  const canPost =
    !!input &&
    input.amountSen !== "0" &&
    !!input.expenseAccountId &&
    !!input.paidFromId

  return (
    <FinancePage
      title={<DocumentTitle number={expense.number} status={expense.status} />}
      back={{ to: "/expenses", label: t("nav.expense") }}
      actions={
        <>
          <Button
            disabled={busy}
            variant="ghost"
            className="text-destructive"
            onClick={() => setConfirm("delete")}
          >
            {t("common.delete")}
          </Button>
          <AsyncButton
            pending={save.isPending}
            disabled={busy || !input}
            variant="outline"
            onClick={() =>
              input &&
              save.mutate(input, {
                onSuccess: () => toast.success(t("common.saved")),
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            {t("finance.saveDraft")}
          </AsyncButton>
          <Button
            disabled={busy || !canPost}
            onClick={() => setConfirm("post")}
          >
            {t("finance.post")}
          </Button>
        </>
      }
    >
      <div className="grid items-start gap-6 xl:grid-cols-[minmax(0,1fr)_17rem]">
        <FieldGroup className="min-w-0 gap-4">
          <div className="grid gap-4 sm:grid-cols-2">
            <Field className="sm:max-w-52">
              <FieldLabel htmlFor={`${id}-date`}>
                {t("finance.date")}
              </FieldLabel>
              <Input
                id={`${id}-date`}
                type="date"
                disabled={busy}
                value={date}
                onChange={(event) => setDate(event.target.value)}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${id}-reference`}>
                {t("finance.reference")}
              </FieldLabel>
              <Input
                id={`${id}-reference`}
                value={reference}
                disabled={busy}
                maxLength={60}
                onChange={(event) => setReference(event.target.value)}
              />
            </Field>
            <Field data-invalid={invalidExpenseAccount}>
              <FieldLabel htmlFor={`${id}-expense`}>
                {t("finance.expenseAccount")}
              </FieldLabel>
              <FinanceSelect
                id={`${id}-expense`}
                label={t("finance.expenseAccount")}
                value={expenseAccountId}
                items={[
                  { value: "none", label: t("finance.choose") },
                  ...accountOptions(accounts, isExpense, expenseAccountId),
                ]}
                onChange={(value) =>
                  setExpenseAccountId(value === "none" ? null : value)
                }
                disabled={busy}
                invalid={invalidExpenseAccount}
              />
              {invalidExpenseAccount && (
                <FieldDescription>
                  {t("error.finance.expenseAccountRequired")}
                </FieldDescription>
              )}
            </Field>
            <Field data-invalid={invalidPaidFrom}>
              <FieldLabel htmlFor={`${id}-paid`}>
                {t("finance.paidFrom")}
              </FieldLabel>
              <FinanceSelect
                id={`${id}-paid`}
                label={t("finance.paidFrom")}
                value={paidFromId}
                items={[
                  { value: "none", label: t("finance.choose") },
                  ...accountOptions(accounts, isCash, paidFromId),
                ]}
                onChange={(value) =>
                  setPaidFromId(value === "none" ? null : value)
                }
                disabled={busy}
                invalid={invalidPaidFrom}
              />
              {invalidPaidFrom && (
                <FieldDescription>
                  {t("error.finance.cashAccountRequired")}
                </FieldDescription>
              )}
            </Field>
            <Field data-invalid={amountSen === null || exceedsLimit}>
              <FieldLabel htmlFor={`${id}-amount`}>
                {t("finance.netAmount")}
              </FieldLabel>
              <Input
                id={`${id}-amount`}
                inputMode="decimal"
                value={amount}
                aria-invalid={amountSen === null || exceedsLimit}
                disabled={busy}
                onChange={(event) => setAmount(event.target.value)}
              />
              {amountSen === null && (
                <FieldDescription>
                  {t("error.finance.invalidMoney")}
                </FieldDescription>
              )}
              {exceedsLimit && (
                <FieldDescription>
                  {t("error.finance.moneyOverflow")}
                </FieldDescription>
              )}
            </Field>
            <SupplierField
              id={`${id}-supplier`}
              supplierId={supplierId}
              suppliers={suppliers}
              snapshot={expense.supplier}
              onChange={setSupplierId}
              busy={busy}
              invalid={invalidSupplier}
            />
            <Field orientation="horizontal" className="self-end py-1">
              <Switch
                id={`${id}-vat`}
                checked={vat}
                disabled={busy}
                onCheckedChange={setVat}
              />
              <FieldLabel htmlFor={`${id}-vat`}>
                {t("finance.inputVat")}
              </FieldLabel>
            </Field>
            {vat && (
              <Field data-invalid={badRate} className="max-w-40">
                <FieldLabel htmlFor={`${id}-rate`}>
                  {t("finance.vatRate")}
                </FieldLabel>
                <Input
                  id={`${id}-rate`}
                  inputMode="decimal"
                  aria-invalid={badRate}
                  value={rate}
                  disabled={busy}
                  onChange={(event) => setRate(event.target.value)}
                />
                {badRate && (
                  <FieldDescription>
                    {t("error.finance.invalidVat")}
                  </FieldDescription>
                )}
              </Field>
            )}
          </div>
          <Field>
            <FieldLabel htmlFor={`${id}-notes`}>
              {t("finance.notes")}
            </FieldLabel>
            <Textarea
              id={`${id}-notes`}
              value={notes}
              disabled={busy}
              maxLength={500}
              onChange={(event) => setNotes(event.target.value)}
            />
          </Field>
        </FieldGroup>

        <ExpenseTotals net={net} tax={tax} total={total} />
      </div>

      {confirm === "post" && input && (
        <FinanceDialog
          title={t("finance.postEntryTitle", { number: expense.number })}
          description={t("finance.postExpenseQuestion")}
          action={t("finance.post")}
          busy={post.isPending}
          close={() => setConfirm(null)}
          submit={() =>
            post.mutate(input, {
              onSuccess: () => setConfirm(null),
              onError: (error) => toast.error(commandErrorMessage(error)),
            })
          }
        />
      )}
      {confirm === "delete" && (
        <FinanceDialog
          title={t("finance.deleteDraft")}
          description={t("common.deleteNamed", { name: expense.number })}
          action={t("common.delete")}
          busy={remove.isPending}
          destructive
          close={() => setConfirm(null)}
          submit={() =>
            remove.mutate(undefined, {
              onSuccess: () => void navigate({ to: "/expenses" }),
              onError: (error) => toast.error(commandErrorMessage(error)),
            })
          }
        />
      )}
    </FinancePage>
  )
}

function SupplierField({
  id,
  supplierId,
  suppliers,
  snapshot,
  onChange,
  busy,
  invalid,
}: {
  id: string
  supplierId: string | null
  suppliers: Array<PartnerDto>
  snapshot: ExpenseDto["supplier"]
  onChange: (supplierId: string | null) => void
  busy: boolean
  invalid: boolean
}) {
  const t = useT()
  const items = suppliers
    .filter((supplier) => supplier.active)
    .map((supplier) => ({
      value: supplier.id,
      label: `${supplier.code} ${supplier.name}`,
      disabled: false,
    }))
  if (invalid && supplierId && snapshot?.id === supplierId) {
    items.unshift({
      value: supplierId,
      label: `${snapshot.code} ${snapshot.name}`,
      disabled: true,
    })
  }
  return (
    <Field data-invalid={invalid}>
      <FieldLabel htmlFor={id}>{t("finance.optionalSupplier")}</FieldLabel>
      <FinanceSelect
        id={id}
        label={t("finance.optionalSupplier")}
        value={supplierId ?? "none"}
        items={[{ value: "none", label: t("finance.noSupplier") }, ...items]}
        disabled={busy}
        invalid={invalid}
        onChange={(value) => onChange(value === "none" ? null : value)}
      />
      {invalid && (
        <FieldDescription>
          {t("error.finance.supplierRequired")}
        </FieldDescription>
      )}
    </Field>
  )
}

function RecordedExpense({
  expense,
  accounts,
}: {
  expense: ExpenseDto
  accounts: Array<AccountDto>
}) {
  const t = useT()
  const accountLabel = (id: string | null) => {
    const account = accounts.find((row) => row.id === id)
    return account ? accountName(account) : "—"
  }
  const details = [
    { label: t("finance.date"), value: displayDate(expense.date, t) },
    {
      label: t("finance.expenseAccount"),
      value: accountLabel(expense.expenseAccountId),
    },
    { label: t("finance.paidFrom"), value: accountLabel(expense.paidFromId) },
    {
      label: t("finance.supplier"),
      value: expense.supplier
        ? `${expense.supplier.code} ${expense.supplier.name}`
        : "—",
    },
    { label: t("finance.reference"), value: expense.reference || "—" },
    {
      label: t("finance.vatRate"),
      value:
        expense.vatBp === null
          ? "—"
          : t.number(expense.vatBp / 10_000, {
              style: "percent",
              maximumFractionDigits: 2,
            }),
    },
  ]
  return (
    <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_17rem]">
      <dl className="grid min-w-0 gap-4 rounded-lg border p-4 text-sm sm:grid-cols-2">
        {details.map(({ label, value }) => (
          <div key={label} className="flex min-w-0 flex-col gap-1">
            <dt className="text-muted-foreground">{label}</dt>
            <dd className="font-medium wrap-break-word">{value}</dd>
          </div>
        ))}
        {expense.notes && (
          <div className="flex flex-col gap-1 sm:col-span-2">
            <dt className="text-muted-foreground">{t("finance.notes")}</dt>
            <dd className="wrap-break-word whitespace-pre-wrap">
              {expense.notes}
            </dd>
          </div>
        )}
        {expense.entryId && (
          <div className="flex flex-col gap-1">
            <dt className="text-muted-foreground">
              {t("finance.journalEntry")}
            </dt>
            <dd>
              <Link
                to="/journal/$entryId"
                params={{ entryId: expense.entryId }}
                className="font-medium underline underline-offset-4"
              >
                {t("common.open")}
              </Link>
            </dd>
          </div>
        )}
      </dl>
      <div>
        <ExpenseTotals
          net={BigInt(expense.amountSen)}
          tax={BigInt(expense.taxSen)}
          total={BigInt(expense.totalSen)}
        />
      </div>
    </div>
  )
}

function ExpenseTotals({
  net,
  tax,
  total,
}: {
  net: bigint | null
  tax: bigint | null
  total: bigint | null
}) {
  const t = useT()
  const amount = (value: bigint | null) =>
    value === null ? "—" : rupiah(value, t)
  return (
    <dl
      aria-live="polite"
      className="grid grid-cols-[1fr_auto] items-baseline gap-x-4 gap-y-2 rounded-lg border bg-muted/50 p-4 text-sm tabular-nums"
    >
      <dt className="text-muted-foreground">{t("finance.netAmount")}</dt>
      <dd className="text-right">{amount(net)}</dd>
      <dt className="text-muted-foreground">{t("finance.taxAmount")}</dt>
      <dd className="text-right">{amount(tax)}</dd>
      <dt className="font-medium">{t("finance.totalPaid")}</dt>
      <dd className="text-right font-semibold">{amount(total)}</dd>
    </dl>
  )
}
