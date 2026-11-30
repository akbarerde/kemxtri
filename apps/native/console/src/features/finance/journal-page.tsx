import { useId, useState } from "react"
import { Link, useNavigate } from "@tanstack/react-router"
import { useQuery, useSuspenseQuery } from "@tanstack/react-query"
import { IconPlus, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { TableCell, TableRow } from "@workspace/ui/components/table"
import { cn } from "@workspace/ui/lib/utils"

import { TableSkeleton } from "@/components/page-skeleton"
import { useT } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import type {
  AccountDto,
  EntryDto as EntryDto,
  EntryLineDto as EntryLineDto,
  EntryStatus,
  JournalFilter,
  JournalInput,
} from "@workspace/api-client"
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
  emptyRange,
  entryQuery,
  journalQuery,
  useFinanceMutation,
} from "./queries"
import {
  AsyncButton,
  DateRangeFields,
  DatedAction,
  DocumentTitle,
  EmptyRow,
  FinanceDialog,
  FinancePage,
  FinanceSelect,
  FinanceTable,
  QueryFailure,
  StatusBadge,
} from "./ui"
import { toastError } from "@/lib/conflict"
import { useBaseVersion } from "@/lib/base-version"

const sources = [
  "manual",
  "opening",
  "transfer",
  "expense",
  "sales_invoice",
  "sales_payment",
  "goods_receipt",
  "purchase_bill",
  "purchase_close",
  "purchase_payment",
  "production",
  "stock_movement",
  "stock_opname",
  "inventory_opening",
] as const
const statuses: Array<EntryStatus> = ["draft", "posted", "reversed"]

function useSourceLabel() {
  const t = useT()
  return (source: string) => {
    const known = sources.find((item) => item === source)
    return known ? t(`finance.source.${known}`) : source
  }
}

export function JournalPage() {
  const t = useT()
  const id = useId()
  const sourceLabel = useSourceLabel()
  const navigate = useNavigate()
  const [filter, setFilter] = useState<JournalFilter>({
    dates: emptyRange,
    status: null,
    source: null,
  })
  const invalid = invalidRange(filter.dates)
  const {
    data,
    error: queryError,
    isPending,
    refetch,
  } = useQuery({
    ...journalQuery(filter),
    enabled: !invalid,
  })
  const create = useFinanceMutation(() =>
    api.createFinanceEntry(today(), localOffset())
  )
  return (
    <FinancePage
      title={t("nav.journal")}
      actions={
        <AsyncButton
          pending={create.isPending}
          onClick={() =>
            create.mutate(undefined, {
              onSuccess: (entry) =>
                void navigate({
                  to: "/journal/$entryId",
                  params: { entryId: entry.id },
                }),
              onError: (error) => toastError(error),
            })
          }
        >
          {!create.isPending && <IconPlus data-icon="inline-start" />}
          {t("finance.newEntry")}
        </AsyncButton>
      }
    >
      <div className="flex flex-wrap items-end gap-3">
        <DateRangeFields
          dates={filter.dates}
          onChange={(dates) => setFilter((current) => ({ ...current, dates }))}
        />
        <Field className="w-36">
          <FieldLabel htmlFor={`${id}-status`}>{t("common.status")}</FieldLabel>
          <FinanceSelect<EntryStatus | "all">
            id={`${id}-status`}
            label={t("common.status")}
            value={filter.status ?? "all"}
            items={[
              { value: "all", label: t("common.all") },
              ...statuses.map((value) => ({
                value,
                label: t(`finance.status.${value}`),
              })),
            ]}
            onChange={(status) =>
              setFilter((current) => ({
                ...current,
                status: status === "all" ? null : status,
              }))
            }
          />
        </Field>
        <Field className="w-40">
          <FieldLabel htmlFor={`${id}-source`}>
            {t("finance.source")}
          </FieldLabel>
          <FinanceSelect
            id={`${id}-source`}
            label={t("finance.source")}
            value={filter.source ?? "all"}
            items={[
              { value: "all", label: t("common.all") },
              ...sources.map((value) => ({ value, label: sourceLabel(value) })),
            ]}
            onChange={(source) =>
              setFilter((current) => ({
                ...current,
                source: source === "all" ? null : source,
              }))
            }
          />
        </Field>
      </div>

      {invalid && (
        <p role="alert" className="text-sm text-destructive">
          {t("error.finance.invalidRange")}
        </p>
      )}
      {!invalid && queryError && (
        <QueryFailure error={queryError} retry={() => void refetch()} />
      )}
      {!invalid && isPending && <TableSkeleton columns={5} />}
      {!invalid && data && (
        <FinanceTable
          headings={[
            t("finance.number"),
            t("finance.date"),
            t("finance.source"),
            t("common.status"),
            t("finance.memo"),
          ]}
        >
          {data.length === 0 && (
            <EmptyRow columns={5}>{t("finance.emptyJournal")}</EmptyRow>
          )}
          {data.map((entry) => (
            <TableRow key={entry.id}>
              <TableCell>
                <Link
                  to="/journal/$entryId"
                  params={{ entryId: entry.id }}
                  className="font-mono font-medium underline-offset-4 hover:underline"
                >
                  {entry.number}
                </Link>
              </TableCell>
              <TableCell>{displayDate(entry.date, t)}</TableCell>
              <TableCell>{sourceLabel(entry.source)}</TableCell>
              <TableCell>
                <StatusBadge status={entry.status} />
              </TableCell>
              <TableCell className="max-w-80 truncate">
                {memoText(entry.memo, t) || "—"}
              </TableCell>
            </TableRow>
          ))}
        </FinanceTable>
      )}
    </FinancePage>
  )
}

type DraftLine = {
  id: string
  accountId: string | null
  debit: string
  credit: string
  memo: string
}

function blankLine(): DraftLine {
  return {
    id: crypto.randomUUID(),
    accountId: null,
    debit: "",
    credit: "",
    memo: "",
  }
}

export function JournalEntryPage({ entryId }: { entryId: string }) {
  const { data } = useSuspenseQuery(entryQuery(entryId))
  const { data: accounts } = useSuspenseQuery(accountsQuery)
  return <EntryDocument key={entryId} data={data} accounts={accounts} />
}

function EntryDocument({
  data,
  accounts,
}: {
  data: EntryDto
  accounts: Array<AccountDto>
}) {
  const t = useT()
  const id = useId()
  const navigate = useNavigate()
  const sourceLabel = useSourceLabel()
  const { entry } = data
  const draft = entry.status === "draft"
  const canReverse =
    entry.status === "posted" && entry.source === "manual" && !entry.reversalOf
  const [date, setDate] = useState(entry.date)
  const [memo, setMemo] = useState(entry.memo)
  const [confirm, setConfirm] = useState<"post" | "delete" | "reverse" | null>(
    null
  )
  const [lines, setLines] = useState<Array<DraftLine>>(() =>
    data.lines.length
      ? data.lines.map((line) => ({
          id: crypto.randomUUID(),
          accountId: line.accountId,
          debit: line.debitSen === "0" ? "" : scaledInput(line.debitSen, t),
          credit: line.creditSen === "0" ? "" : scaledInput(line.creditSen, t),
          memo: line.memo,
        }))
      : [blankLine(), blankLine()]
  )
  const base = useBaseVersion(entry.version)
  const save = useFinanceMutation(async (input: JournalInput) => {
    const saved = await api.saveFinanceEntry(entry.id, input)
    base.saved()
    return saved
  })
  const post = useFinanceMutation((input: JournalInput) =>
    api.postFinanceEntry(entry.id, input)
  )
  const remove = useFinanceMutation(() => api.deleteFinanceEntry(entry.id))
  const reverse = useFinanceMutation((reversalDate: string) =>
    api.reverseFinanceEntry(entry.id, reversalDate, localOffset())
  )
  const busy =
    save.isPending || post.isPending || remove.isPending || reverse.isPending

  const accountById = new Map(accounts.map((account) => [account.id, account]))
  // Inventory and 2-1110 are kept by documents (the backend refuses them).
  const eligible = (account: AccountDto) =>
    account.active &&
    !account.hasChildren &&
    account.role !== "inventory" &&
    account.role !== "unbilled_payable"
  const options = (current: string | null) =>
    accountOptions(accounts, eligible, current)
  const parsed = lines.map((line) => ({
    ...line,
    debitSen: readScaled(line.debit, t),
    creditSen: readScaled(line.credit, t),
    entered: !!(
      line.accountId ||
      line.debit.trim() ||
      line.credit.trim() ||
      line.memo.trim()
    ),
  }))
  const populated = parsed.filter((line) => line.entered)
  const invalidAmount = populated.some(
    (line) => line.debitSen === null || line.creditSen === null
  )
  const invalidSide = populated.some(
    (line) => (line.debitSen === "0") === (line.creditSen === "0")
  )
  const complete = populated.flatMap(
    ({ accountId, debitSen, creditSen, memo: lineMemo }) => {
      const account = accountId ? accountById.get(accountId) : null
      if (
        !account ||
        !eligible(account) ||
        debitSen === null ||
        creditSen === null ||
        (debitSen === "0") === (creditSen === "0")
      )
        return []
      return [{ accountId: account.id, debitSen, creditSen, memo: lineMemo }]
    }
  )
  const input: JournalInput | null =
    date && complete.length === populated.length
      ? { date, memo, lines: complete, expectedVersion: base.get() }
      : null
  const sums = (
    journalLines: Array<{ debitSen: string | null; creditSen: string | null }>
  ) =>
    journalLines.reduce(
      ({ debit, credit }, line) => ({
        debit: debit + BigInt(line.debitSen ?? 0),
        credit: credit + BigInt(line.creditSen ?? 0),
      }),
      { debit: 0n, credit: 0n }
    )
  const { debit, credit } = sums(draft ? parsed : data.lines)
  const balanced = debit === credit && debit > 0n
  const canPost = !!input && complete.length >= 2 && balanced

  function updateLine(lineId: string, update: Partial<DraftLine>) {
    setLines((current) =>
      current.map((line) =>
        line.id === lineId ? { ...line, ...update } : line
      )
    )
  }

  const headings = [
    t("finance.account"),
    { label: t("finance.normal.debit"), numeric: true as const },
    { label: t("finance.normal.credit"), numeric: true as const },
    t("finance.lineMemo"),
  ]

  function readOnlyRow(line: EntryLineDto, index: number) {
    const account = line.accountId ? accountById.get(line.accountId) : null
    return (
      <TableRow key={index}>
        <TableCell className="font-medium">
          {account ? accountName(account) : "—"}
        </TableCell>
        <TableCell className="text-right tabular-nums">
          {line.debitSen === "0" ? "—" : rupiah(line.debitSen, t)}
        </TableCell>
        <TableCell className="text-right tabular-nums">
          {line.creditSen === "0" ? "—" : rupiah(line.creditSen, t)}
        </TableCell>
        <TableCell className="whitespace-normal">{line.memo || "—"}</TableCell>
      </TableRow>
    )
  }

  return (
    <FinancePage
      title={<DocumentTitle number={entry.number} status={entry.status} />}
      subtitle={
        <div className="flex flex-wrap gap-x-3 gap-y-1">
          <span>{sourceLabel(entry.source)}</span>
          {!draft && <span>{displayDate(entry.date, t)}</span>}
          {entry.reversalOf && (
            <Link
              className="underline underline-offset-4"
              to="/journal/$entryId"
              params={{ entryId: entry.reversalOf }}
            >
              {t("finance.originalEntry")}
            </Link>
          )}
          {entry.source === "expense" && entry.sourceId && (
            <Link
              className="underline underline-offset-4"
              to="/expenses/$expenseId"
              params={{ expenseId: entry.sourceId }}
            >
              {t("finance.source.expense")}
            </Link>
          )}
        </div>
      }
      back={{ to: "/journal", label: t("nav.journal") }}
      actions={
        draft ? (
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
                  onError: (error) => toastError(error),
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
        ) : canReverse ? (
          <Button variant="outline" onClick={() => setConfirm("reverse")}>
            {t("finance.reverse")}
          </Button>
        ) : undefined
      }
    >
      {draft ? (
        <FieldGroup className="max-w-2xl flex-row flex-wrap gap-4">
          <Field className="w-44">
            <FieldLabel htmlFor={`${id}-date`}>{t("finance.date")}</FieldLabel>
            <Input
              id={`${id}-date`}
              type="date"
              value={date}
              disabled={busy}
              onChange={(event) => setDate(event.target.value)}
            />
          </Field>
          <Field className="min-w-48 flex-1">
            <FieldLabel htmlFor={`${id}-memo`}>{t("finance.memo")}</FieldLabel>
            <Input
              id={`${id}-memo`}
              maxLength={200}
              value={memo}
              disabled={busy}
              onChange={(event) => setMemo(event.target.value)}
            />
          </Field>
        </FieldGroup>
      ) : (
        entry.memo && <p className="text-sm">{memoText(entry.memo, t)}</p>
      )}

      <div className="flex flex-col gap-3">
        <FinanceTable
          headings={draft ? [...headings, ""] : headings}
          className={draft ? "min-w-150" : undefined}
        >
          {draft && lines.length === 0 && (
            <EmptyRow columns={5}>{t("finance.emptyLines")}</EmptyRow>
          )}
          {!draft && data.lines.map(readOnlyRow)}
          {draft &&
            parsed.map((line, index) => {
              const position = { line: index + 1 }
              const sameSide =
                line.entered &&
                line.debitSen !== null &&
                line.creditSen !== null &&
                (line.debitSen === "0") === (line.creditSen === "0")
              const account = line.accountId
                ? accountById.get(line.accountId)
                : null
              return (
                <TableRow key={line.id}>
                  <TableCell className="w-2/5 min-w-48">
                    <FinanceSelect
                      label={t("finance.journalLineAccount", position)}
                      value={line.accountId}
                      items={options(line.accountId)}
                      disabled={busy}
                      invalid={line.entered && (!account || !eligible(account))}
                      onChange={(accountId) =>
                        updateLine(line.id, { accountId })
                      }
                    />
                  </TableCell>
                  <TableCell className="w-32">
                    <Input
                      aria-label={t("finance.journalLineDebit", position)}
                      aria-invalid={line.debitSen === null || sameSide}
                      inputMode="decimal"
                      autoComplete="off"
                      className="text-right tabular-nums"
                      value={line.debit}
                      disabled={busy}
                      onChange={(event) =>
                        updateLine(line.id, { debit: event.target.value })
                      }
                    />
                  </TableCell>
                  <TableCell className="w-32">
                    <Input
                      aria-label={t("finance.journalLineCredit", position)}
                      aria-invalid={line.creditSen === null || sameSide}
                      inputMode="decimal"
                      autoComplete="off"
                      className="text-right tabular-nums"
                      value={line.credit}
                      disabled={busy}
                      onChange={(event) =>
                        updateLine(line.id, { credit: event.target.value })
                      }
                    />
                  </TableCell>
                  <TableCell>
                    <Input
                      aria-label={t("finance.journalLineMemo", position)}
                      maxLength={120}
                      value={line.memo}
                      disabled={busy}
                      onChange={(event) =>
                        updateLine(line.id, { memo: event.target.value })
                      }
                    />
                  </TableCell>
                  <TableCell className="w-10 text-right">
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={t("finance.removeLine", position)}
                      disabled={busy}
                      onClick={() =>
                        setLines((current) =>
                          current.filter((row) => row.id !== line.id)
                        )
                      }
                    >
                      <IconTrash />
                    </Button>
                  </TableCell>
                </TableRow>
              )
            })}
        </FinanceTable>
        <div className="flex flex-wrap justify-between gap-3">
          {draft && (
            <Button
              variant="outline"
              size="sm"
              disabled={busy}
              onClick={() => setLines((current) => [...current, blankLine()])}
            >
              <IconPlus data-icon="inline-start" />
              {t("finance.addLine")}
            </Button>
          )}
          <dl
            aria-live="polite"
            className="ml-auto grid grid-cols-[auto_auto] gap-x-7 gap-y-1 rounded-lg border bg-muted/50 px-4 py-3 text-right text-sm tabular-nums"
          >
            <dt className="text-left text-muted-foreground">
              {t("finance.debitTotal")}
            </dt>
            <dd>{rupiah(debit, t)}</dd>
            <dt className="text-left text-muted-foreground">
              {t("finance.creditTotal")}
            </dt>
            <dd>{rupiah(credit, t)}</dd>
            <dt className="text-left font-medium">{t("finance.difference")}</dt>
            <dd
              className={cn(
                "font-medium",
                debit !== credit && "text-destructive"
              )}
            >
              {rupiah(debit - credit, t)}
            </dd>
          </dl>
        </div>
        {draft && populated.length !== complete.length && (
          <p role="status" className="text-sm text-destructive">
            {t(
              invalidAmount
                ? "error.finance.invalidMoney"
                : invalidSide
                  ? "error.finance.oneSide"
                  : "error.finance.accountNotPostable"
            )}
          </p>
        )}
      </div>

      {confirm === "post" && input && (
        <FinanceDialog
          title={t("finance.postEntryTitle", { number: entry.number })}
          description={t("finance.postEntryQuestion")}
          action={t("finance.post")}
          busy={post.isPending}
          close={() => setConfirm(null)}
          submit={() =>
            post.mutate(input, {
              onSuccess: () => setConfirm(null),
              onError: (error) => toastError(error),
            })
          }
        />
      )}
      {confirm === "delete" && (
        <FinanceDialog
          title={t("finance.deleteDraft")}
          description={t("common.deleteNamed", { name: entry.number })}
          action={t("common.delete")}
          busy={remove.isPending}
          destructive
          close={() => setConfirm(null)}
          submit={() =>
            remove.mutate(undefined, {
              onSuccess: () => void navigate({ to: "/journal" }),
              onError: (error) => toastError(error),
            })
          }
        />
      )}
      {confirm === "reverse" && (
        <DatedAction
          title={t("finance.reverseEntryTitle", { number: entry.number })}
          description={t("finance.reverseEntryQuestion")}
          action={t("finance.reverse")}
          busy={reverse.isPending}
          close={() => setConfirm(null)}
          submit={(reversalDate) =>
            reverse.mutate(reversalDate, {
              onSuccess: (reversalId) =>
                void navigate({
                  to: "/journal/$entryId",
                  params: { entryId: reversalId },
                }),
              onError: (error) => toastError(error),
            })
          }
        />
      )}
    </FinancePage>
  )
}
