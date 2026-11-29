import type { ReactNode } from "react"
import { Separator } from "@workspace/ui/components/separator"

import { formatMoney } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"

interface Amounts {
  subtotal: number | null
  tax: number | null
  total: number | null
}

export function SalesTotals({
  amounts,
  showTax,
  taxRate,
  balance,
  payment,
}: {
  amounts: Amounts | null
  showTax: boolean
  taxRate: number | null
  balance?: { paid: number | null; outstanding: number | null }
  payment?: boolean
}) {
  const t = useT()
  const money = (value: number | null | undefined) =>
    value == null ? "—" : formatMoney(value, t)

  return (
    <dl className="flex w-full flex-col gap-2.5 text-sm tabular-nums">
      {!payment && (
        <>
          <AmountRow label={t("sales.subtotal")}>
            {money(amounts?.subtotal)}
          </AmountRow>
          {showTax && (
            <AmountRow
              label={
                taxRate === null
                  ? t("sales.tax")
                  : t("sales.taxAtRate", { rate: taxRate / 100 })
              }
            >
              {money(amounts?.tax)}
            </AmountRow>
          )}
          <Separator />
        </>
      )}
      <AmountRow label={t(payment ? "sales.amount" : "sales.total")} prominent>
        {money(amounts?.total)}
      </AmountRow>
      {balance && (
        <>
          <Separator />
          <AmountRow label={t("sales.paid")}>{money(balance.paid)}</AmountRow>
          <AmountRow label={t("sales.outstanding")} prominent>
            {money(balance.outstanding)}
          </AmountRow>
        </>
      )}
    </dl>
  )
}

function AmountRow({
  label,
  prominent,
  children,
}: {
  label: string
  prominent?: boolean
  children: ReactNode
}) {
  return (
    <div className="flex items-baseline justify-between gap-4">
      <dt className={prominent ? "font-semibold" : "text-muted-foreground"}>
        {label}
      </dt>
      <dd
        className={
          prominent ? "font-semibold whitespace-nowrap" : "whitespace-nowrap"
        }
      >
        {children}
      </dd>
    </div>
  )
}
