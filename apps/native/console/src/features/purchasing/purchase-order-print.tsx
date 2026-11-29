import { createPortal } from "react-dom"
import { useQuery } from "@tanstack/react-query"

import { formatMoney, formatQty } from "@/features/inventory/format"
import { companyQuery } from "@/features/sales/print/company-query"
import { useT } from "@/lib/i18n"
import type { PurchaseOrderDto_Serialize as PurchaseOrderDto } from "@/lib/ipc/bindings"
import { formatDate } from "./model"
import "./purchase-order-print.css"

export function PurchaseOrderPrint({ order }: { order: PurchaseOrderDto }) {
  const t = useT()
  const { number, status, date, supplier } = order.summary
  // The shop's print details from Settings → Company (shared with Sales).
  const { data: company } = useQuery(companyQuery)

  return createPortal(
    <article className="purchase-order-print">
      <header className="purchase-order-print__header">
        <div>
          <p className="purchase-order-print__company">
            {company?.name || t("sales.company.fallback")}
          </p>
          {company?.address && (
            <p className="whitespace-pre-wrap">{company.address}</p>
          )}
          {(company?.phone || company?.email) && (
            <p>{[company.phone, company.email].filter(Boolean).join(" · ")}</p>
          )}
          {company?.taxId && (
            <p>
              {t("purchasing.taxId")} {company.taxId}
            </p>
          )}
        </div>
        <div>
          <h1>{t("purchasing.order")}</h1>
          <p className="purchase-order-print__number">{number}</p>
          {(status === "draft" || status === "cancelled") && (
            <p>{t(`purchasing.status.${status}`)}</p>
          )}
        </div>
      </header>
      <div className="purchase-order-print__details">
        <div>
          <h2>{t("purchasing.supplier")}</h2>
          <p>
            <strong>{supplier.name}</strong> · {supplier.code}
          </p>
          {supplier.address && (
            <p className="whitespace-pre-wrap">{supplier.address}</p>
          )}
          {supplier.city && <p>{supplier.city}</p>}
          {supplier.taxId && (
            <p>
              {t("purchasing.taxId")} {supplier.taxId}
            </p>
          )}
        </div>
        <dl>
          <div>
            <dt>{t("purchasing.date")}</dt>
            <dd>{formatDate(date, t)}</dd>
          </div>
          {order.expectedDate && (
            <div>
              <dt>{t("purchasing.expectedDate")}</dt>
              <dd>{formatDate(order.expectedDate, t)}</dd>
            </div>
          )}
        </dl>
      </div>
      <table>
        <thead>
          <tr>
            <th scope="col">{t("common.description")}</th>
            <th scope="col">{t("purchasing.quantity")}</th>
            <th scope="col">{t("purchasing.unitPrice")}</th>
            <th scope="col">{t("purchasing.discount")}</th>
            <th scope="col">{t("purchasing.amount")}</th>
          </tr>
        </thead>
        <tbody>
          {order.lines.map((line) => (
            <tr key={line.id}>
              <td>{line.description}</td>
              <td>
                {formatQty(line.quantity, t)} {line.item.uom}
              </td>
              <td>{formatMoney(line.unitPrice, t)}</td>
              <td>{t.number(line.discountBp / 100)}%</td>
              <td>{formatMoney(line.amount, t)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <dl className="purchase-order-print__totals">
        <div>
          <dt>{t("purchasing.subtotal")}</dt>
          <dd>{formatMoney(order.amounts.subtotal, t)}</dd>
        </div>
        {order.amounts.taxRateBp !== null && (
          <div>
            <dt>
              {t("purchasing.taxWithRate", {
                rate: order.amounts.taxRateBp / 100,
              })}
            </dt>
            <dd>{formatMoney(order.amounts.tax, t)}</dd>
          </div>
        )}
        <div className="purchase-order-print__total">
          <dt>{t("purchasing.total")}</dt>
          <dd>{formatMoney(order.amounts.total, t)}</dd>
        </div>
      </dl>
      {order.notes && (
        <section className="purchase-order-print__notes">
          <h2>{t("purchasing.notes")}</h2>
          <p className="whitespace-pre-wrap">{order.notes}</p>
        </section>
      )}
    </article>,
    document.body
  )
}
