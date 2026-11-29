import { useId, useState } from "react"
import { Link } from "@tanstack/react-router"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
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
import { TableCell, TableRow } from "@workspace/ui/components/table"

import { TableSkeleton } from "@/components/page-skeleton"
import { useT } from "@/lib/i18n"
import { commands } from "@/lib/ipc/bindings"
import type {
  AccountDto,
  CashBankAccountDto,
  TransferDto,
  TransferInput,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { BankAccountDialog } from "./accounts-page"
import {
  accountName,
  accountOptions,
  displayDate,
  invalidRange,
  localOffset,
  readScaled,
  rupiah,
  scaledInput,
  today,
  memoText,
} from "./format"
import {
  accountsQuery,
  cashBankQuery,
  emptyRange,
  statementQuery,
  transfersQuery,
  useFinanceMutation,
} from "./queries"
import {
  DateRangeFields,
  DatedAction,
  EmptyRow,
  FinanceDialog,
  FinancePage,
  FinanceSelect,
  FinanceTable,
  QueryFailure,
  StatusBadge,
} from "./ui"

export function CashBankPage() {
  const t = useT()
  const { data: cashBank } = useSuspenseQuery(cashBankQuery)
  const { data: accounts } = useSuspenseQuery(accountsQuery)
  const { data: transfers } = useSuspenseQuery(transfersQuery)
  const [addingBank, setAddingBank] = useState(false)
  const [transferring, setTransferring] = useState(false)
  const [opening, setOpening] = useState<CashBankAccountDto | null>(null)
  const [voiding, setVoiding] = useState<TransferDto | null>(null)
  const cashAccounts = cashBank
    .filter(({ account }) => !account.hasChildren)
    .map(({ account }) => account)
  // A parent (1-1200 Bank once bank accounts exist) can't be posted to: it
  // shows the total of its sub-accounts instead of its own empty balance.
  const balanceOf = (account: AccountDto) =>
    account.hasChildren
      ? cashBank
          .filter((row) => row.account.parentId === account.id)
          .reduce(
            (sum, row) => sum + BigInt(row.account.balanceSen),
            BigInt(account.balanceSen)
          )
      : account.balanceSen
  const accountById = new Map(accounts.map((account) => [account.id, account]))
  const label = (id: string) => {
    const account = accountById.get(id)
    return account ? accountName(account) : "—"
  }
  const voidTransfer = useFinanceMutation(
    ({ id, date }: { id: string; date: string }) =>
      commands.voidFinanceTransfer(id, date, localOffset())
  )

  return (
    <FinancePage
      title={t("nav.cashBank")}
      actions={
        <>
          <Button variant="outline" onClick={() => setAddingBank(true)}>
            {t("finance.addBank")}
          </Button>
          <Button
            disabled={cashAccounts.length < 2}
            onClick={() => setTransferring(true)}
          >
            <IconPlus data-icon="inline-start" />
            {t("finance.newTransfer")}
          </Button>
        </>
      }
    >
      <FinanceTable
        headings={[
          t("finance.code"),
          t("finance.account"),
          { label: t("finance.balance"), numeric: true },
          "",
        ]}
      >
        {cashBank.length === 0 && (
          <EmptyRow columns={4}>{t("finance.emptyCashBank")}</EmptyRow>
        )}
        {cashBank.map((row) => (
          <TableRow key={row.account.id}>
            <TableCell className="font-mono text-xs text-muted-foreground">
              {row.account.code}
            </TableCell>
            <TableCell
              className={
                row.account.parentId ? "pl-6 font-medium" : "font-medium"
              }
            >
              {row.account.name}
            </TableCell>
            <TableCell
              className={
                row.account.hasChildren
                  ? "text-right text-muted-foreground tabular-nums"
                  : "text-right tabular-nums"
              }
            >
              {rupiah(balanceOf(row.account), t)}
            </TableCell>
            <TableCell>
              <div className="flex justify-end gap-2">
                {!row.account.hasChildren && (
                  <Link
                    className="inline-flex items-center px-2 font-medium underline-offset-4 hover:underline"
                    to="/cash-bank/$accountId"
                    params={{ accountId: row.account.id }}
                  >
                    {t("finance.statement")}
                  </Link>
                )}
                {!row.account.hasChildren && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => setOpening(row)}
                  >
                    {t(
                      row.opening
                        ? "finance.editOpeningBalance"
                        : "finance.setOpeningBalance"
                    )}
                  </Button>
                )}
              </div>
            </TableCell>
          </TableRow>
        ))}
      </FinanceTable>

      <section
        aria-labelledby="finance-transfers"
        className="flex flex-col gap-3"
      >
        <h2
          id="finance-transfers"
          className="font-heading text-lg font-semibold"
        >
          {t("finance.transfers")}
        </h2>
        <FinanceTable
          headings={[
            t("finance.number"),
            t("finance.date"),
            t("finance.transferFrom"),
            t("finance.transferTo"),
            { label: t("finance.amount"), numeric: true },
            t("common.status"),
            "",
          ]}
        >
          {transfers.length === 0 && (
            <EmptyRow columns={7}>{t("finance.emptyTransfers")}</EmptyRow>
          )}
          {transfers.map((transfer) => (
            <TableRow key={transfer.id}>
              <TableCell>
                <Link
                  to="/journal/$entryId"
                  params={{ entryId: transfer.entryId }}
                  className="font-mono font-medium underline-offset-4 hover:underline"
                >
                  {transfer.number}
                </Link>
              </TableCell>
              <TableCell>{displayDate(transfer.date, t)}</TableCell>
              <TableCell className="wrap-anywhere whitespace-normal">
                {label(transfer.fromAccountId)}
              </TableCell>
              <TableCell className="wrap-anywhere whitespace-normal">
                {label(transfer.toAccountId)}
              </TableCell>
              <TableCell className="text-right tabular-nums">
                {rupiah(transfer.amountSen, t)}
              </TableCell>
              <TableCell>
                <StatusBadge status={transfer.status} />
              </TableCell>
              <TableCell className="text-right">
                {transfer.status === "posted" && (
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => setVoiding(transfer)}
                  >
                    {t("finance.void")}
                  </Button>
                )}
              </TableCell>
            </TableRow>
          ))}
        </FinanceTable>
      </section>

      {addingBank && <BankAccountDialog close={() => setAddingBank(false)} />}
      {transferring && (
        <TransferDialog
          accounts={cashAccounts}
          close={() => setTransferring(false)}
        />
      )}
      {opening && (
        <OpeningDialog row={opening} close={() => setOpening(null)} />
      )}
      {voiding && (
        <DatedAction
          title={t("finance.voidTitle", { number: voiding.number })}
          description={t("finance.voidTransferQuestion")}
          action={t("finance.void")}
          busy={voidTransfer.isPending}
          close={() => setVoiding(null)}
          submit={(date) =>
            voidTransfer.mutate(
              { id: voiding.id, date },
              {
                onSuccess: () => setVoiding(null),
                onError: (error) => toast.error(commandErrorMessage(error)),
              }
            )
          }
        />
      )}
    </FinancePage>
  )
}

function OpeningDialog({
  row,
  close,
}: {
  row: CashBankAccountDto
  close: () => void
}) {
  const t = useT()
  const id = useId()
  const [date, setDate] = useState(row.opening?.date ?? today())
  const [text, setText] = useState(
    row.opening ? scaledInput(row.opening.amountSen, t) : ""
  )
  const amountSen = readScaled(text, t, true)
  const save = useFinanceMutation((amount: string) =>
    commands.setFinanceOpeningBalance(
      row.account.id,
      date,
      amount,
      localOffset()
    )
  )
  const action = t(
    row.opening ? "finance.editOpeningBalance" : "finance.setOpeningBalance"
  )
  return (
    <FinanceDialog
      title={action}
      description={
        row.opening ? t("finance.editOpeningHelp") : accountName(row.account)
      }
      action={t("common.save")}
      busy={save.isPending}
      disabled={
        !date || amountSen === null || (amountSen === "0" && !row.opening)
      }
      close={close}
      submit={() =>
        amountSen !== null &&
        save.mutate(amountSen, {
          onSuccess: close,
          onError: (error) => toast.error(commandErrorMessage(error)),
        })
      }
    >
      <FieldGroup className="gap-3">
        <Field>
          <FieldLabel htmlFor={`${id}-date`}>{t("finance.date")}</FieldLabel>
          <Input
            id={`${id}-date`}
            type="date"
            value={date}
            onChange={(event) => setDate(event.target.value)}
          />
        </Field>
        <Field data-invalid={amountSen === null}>
          <FieldLabel htmlFor={`${id}-amount`}>
            {t("finance.openingAmount")}
          </FieldLabel>
          <Input
            id={`${id}-amount`}
            inputMode="decimal"
            aria-invalid={amountSen === null}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          <FieldDescription>
            {amountSen === null
              ? t("error.finance.invalidMoney")
              : t("finance.openingAmountHelp")}
          </FieldDescription>
        </Field>
      </FieldGroup>
    </FinanceDialog>
  )
}

function TransferDialog({
  accounts,
  close,
}: {
  accounts: Array<AccountDto>
  close: () => void
}) {
  const t = useT()
  const id = useId()
  const [date, setDate] = useState(today)
  const [from, setFrom] = useState<string | null>(null)
  const [to, setTo] = useState<string | null>(null)
  const [amount, setAmount] = useState("")
  const [memo, setMemo] = useState("")
  const amountSen = readScaled(amount, t)
  const valid =
    !!date &&
    !!from &&
    !!to &&
    from !== to &&
    amountSen !== null &&
    amountSen !== "0"
  const create = useFinanceMutation((input: TransferInput) =>
    commands.createFinanceTransfer(input, localOffset())
  )

  function submit() {
    if (!valid) return
    create.mutate(
      { date, fromAccountId: from, toAccountId: to, amountSen, memo },
      {
        onSuccess: close,
        onError: (error) => toast.error(commandErrorMessage(error)),
      }
    )
  }

  return (
    <FinanceDialog
      title={t("finance.newTransfer")}
      action={t("common.create")}
      busy={create.isPending}
      disabled={!valid}
      close={close}
      submit={submit}
    >
      <FieldGroup className="gap-3">
        <Field>
          <FieldLabel htmlFor={`${id}-date`}>{t("finance.date")}</FieldLabel>
          <Input
            id={`${id}-date`}
            type="date"
            value={date}
            onChange={(event) => setDate(event.target.value)}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-from`}>
            {t("finance.transferFrom")}
          </FieldLabel>
          <FinanceSelect
            id={`${id}-from`}
            label={t("finance.transferFrom")}
            items={accountOptions(accounts, (account) => account.id !== to)}
            value={from}
            onChange={setFrom}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-to`}>
            {t("finance.transferTo")}
          </FieldLabel>
          <FinanceSelect
            id={`${id}-to`}
            label={t("finance.transferTo")}
            items={accountOptions(accounts, (account) => account.id !== from)}
            value={to}
            onChange={setTo}
          />
        </Field>
        <Field data-invalid={amountSen === null}>
          <FieldLabel htmlFor={`${id}-amount`}>
            {t("finance.amount")}
          </FieldLabel>
          <Input
            id={`${id}-amount`}
            inputMode="decimal"
            aria-invalid={amountSen === null}
            value={amount}
            onChange={(event) => setAmount(event.target.value)}
          />
          {amountSen === null && (
            <FieldDescription>
              {t("error.finance.invalidMoney")}
            </FieldDescription>
          )}
        </Field>
        <Field>
          <FieldLabel htmlFor={`${id}-memo`}>{t("finance.memo")}</FieldLabel>
          <Input
            id={`${id}-memo`}
            maxLength={200}
            value={memo}
            onChange={(event) => setMemo(event.target.value)}
          />
        </Field>
      </FieldGroup>
    </FinanceDialog>
  )
}

export function StatementPage({ accountId }: { accountId: string }) {
  const t = useT()
  const { data: overview } = useSuspenseQuery(
    statementQuery(accountId, emptyRange)
  )
  const [dates, setDates] = useState(emptyRange)
  const invalid = invalidRange(dates)
  const { data, error, isPending, refetch } = useQuery({
    ...statementQuery(accountId, dates),
    enabled: !invalid,
  })
  return (
    <FinancePage
      title={t("finance.statement")}
      subtitle={accountName(overview.account)}
      back={{ to: "/cash-bank", label: t("nav.cashBank") }}
    >
      <div className="flex flex-wrap items-end justify-between gap-4">
        <DateRangeFields dates={dates} onChange={setDates} />
        <div className="flex flex-col items-end">
          <span className="text-sm text-muted-foreground">
            {t("finance.currentBalance")}
          </span>
          <strong className="font-heading text-xl tabular-nums">
            {rupiah(overview.account.balanceSen, t)}
          </strong>
        </div>
      </div>
      {invalid && (
        <p role="alert" className="text-sm text-destructive">
          {t("error.finance.invalidRange")}
        </p>
      )}
      {!invalid && error && (
        <QueryFailure error={error} retry={() => void refetch()} />
      )}
      {!invalid && isPending && <TableSkeleton columns={6} />}
      {!invalid && data && (
        <>
          <FinanceTable
            headings={[
              t("finance.date"),
              t("finance.journalEntry"),
              t("finance.memo"),
              { label: t("finance.normal.debit"), numeric: true },
              { label: t("finance.normal.credit"), numeric: true },
              { label: t("finance.runningBalance"), numeric: true },
            ]}
          >
            {dates.from && (
              <TableRow className="bg-muted/50">
                <TableCell colSpan={5}>{t("finance.broughtForward")}</TableCell>
                <TableCell className="text-right tabular-nums">
                  {rupiah(data.broughtForwardSen, t)}
                </TableCell>
              </TableRow>
            )}
            {data.lines.length === 0 && (
              <EmptyRow columns={6}>{t("finance.emptyStatement")}</EmptyRow>
            )}
            {data.lines.map((line, index) => (
              <TableRow key={`${line.entryId}-${index}`}>
                <TableCell>{displayDate(line.date, t)}</TableCell>
                <TableCell>
                  <Link
                    to="/journal/$entryId"
                    params={{ entryId: line.entryId }}
                    className="font-mono font-medium underline-offset-4 hover:underline"
                  >
                    {line.number}
                  </Link>
                </TableCell>
                <TableCell className="max-w-72 truncate">
                  {memoText(line.memo, t) || "—"}
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {line.debitSen === "0" ? "—" : rupiah(line.debitSen, t)}
                </TableCell>
                <TableCell className="text-right tabular-nums">
                  {line.creditSen === "0" ? "—" : rupiah(line.creditSen, t)}
                </TableCell>
                <TableCell className="text-right font-medium tabular-nums">
                  {rupiah(line.balanceSen, t)}
                </TableCell>
              </TableRow>
            ))}
            <TableRow className="bg-muted/50">
              <TableCell colSpan={5} className="font-medium">
                {t("finance.closingBalance")}
              </TableCell>
              <TableCell className="text-right font-medium tabular-nums">
                {rupiah(data.closingSen, t)}
              </TableCell>
            </TableRow>
          </FinanceTable>
        </>
      )}
    </FinancePage>
  )
}
