import { createPortal } from "react-dom"
import { useQuery } from "@tanstack/react-query"
import { IconPrinter } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"

import { formatMoney } from "@/features/inventory/format"
import { useT } from "@/lib/i18n"
import type {
  SalesCompany,
  SalesDocumentDto_Serialize as SalesDocumentDto,
  SalesKind,
} from "@/lib/ipc/bindings"

import { documentTypes, salesDate, statusLabel } from "../documents"
import { SalesTotals } from "../totals"
import { companyQuery } from "./company-query"

export const canPrint = (kind: SalesKind) =>
  kind === "quotation" || kind === "delivery" || kind === "invoice"

export function SalesPrint({
  record,
  busy,
  dirty,
}: {
  record: SalesDocumentDto
  busy: boolean
  dirty: boolean
}) {
  const t = useT()
  const company = useQuery(companyQuery)
  return (
    <>
      <span title={dirty ? t("sales.saveToPrint") : undefined}>
        <Button
          size="sm"
          variant="outline"
          disabled={busy || dirty || company.isPending}
          onClick={() => {
            if (company.data) window.print()
            else void company.refetch()
          }}
        >
          <IconPrinter data-icon="inline-start" />
          {t(
            company.isError && !company.data
              ? "sales.retryPrint"
              : "sales.print"
          )}
        </Button>
      </span>
      {company.data &&
        createPortal(
          <PrintDocument record={record} company={company.data} />,
          document.body
        )}
    </>
  )
}

function PrintDocument({
  record,
  company,
}: {
  record: SalesDocumentDto
  company: SalesCompany
}) {
  const t = useT()
  const { kind, number, status, date, customer, total, paymentStatus } =
    record.summary
  const delivery = kind === "delivery"
  const invoice = kind === "invoice"

  return (
    <article className="sales-print-document">
      <header className="sales-print-heading">
        <div className="sales-print-address">
          <p className="sales-print-company">
            {company.name || t("sales.company.fallback")}
          </p>
          {company.address && <p>{company.address}</p>}
          {(company.phone || company.email) && (
            <p>{[company.phone, company.email].filter(Boolean).join(" · ")}</p>
          )}
          {company.taxId && (
            <p>{t("sales.customerTaxId", { id: company.taxId })}</p>
          )}
        </div>
        <div>
          <h1>{t(documentTypes[kind].single)}</h1>
          <p className="sales-print-number">{number}</p>
          <p>{statusLabel(t, status)}</p>
        </div>
      </header>

      <div className="sales-print-meta">
        <section className="sales-print-address">
          <h2>{t("sales.customer")}</h2>
          <p>
            <strong>{customer.name}</strong> · {customer.code}
          </p>
          {customer.address && <p>{customer.address}</p>}
          {customer.city && <p>{customer.city}</p>}
          {customer.taxId && (
            <p>{t("sales.customerTaxId", { id: customer.taxId })}</p>
          )}
        </section>
        <dl>
          <div>
            <dt>{t("sales.date")}</dt>
            <dd>{salesDate(t, date)}</dd>
          </div>
          {record.validUntil && (
            <div>
              <dt>{t("sales.validUntil")}</dt>
              <dd>{salesDate(t, record.validUntil)}</dd>
            </div>
          )}
          {record.dueDate && (
            <div>
              <dt>{t("sales.dueDate")}</dt>
              <dd>{salesDate(t, record.dueDate)}</dd>
            </div>
          )}
          {paymentStatus && (
            <div>
              <dt>{t("sales.paymentStatus")}</dt>
              <dd>{statusLabel(t, paymentStatus)}</dd>
            </div>
          )}
        </dl>
      </div>

      <table className="sales-print-lines">
        <thead>
          <tr>
            <th scope="col">{t("common.description")}</th>
            <th scope="col">{t("sales.quantity")}</th>
            {!delivery && (
              <>
                <th scope="col">{t("sales.price")}</th>
                <th scope="col">{t("sales.discountPercent")}</th>
                <th scope="col">{t("sales.amount")}</th>
              </>
            )}
          </tr>
        </thead>
        <tbody>
          {record.lines.map((line) => (
            <tr key={line.id}>
              <td>{line.description}</td>
              <td>{t.count(line.quantity)}</td>
              {!delivery && (
                <>
                  <td>{formatMoney(line.price, t)}</td>
                  <td>{t.number(line.discountBp / 100)}</td>
                  <td>{formatMoney(line.amount, t)}</td>
                </>
              )}
            </tr>
          ))}
        </tbody>
      </table>

      {!delivery && (
        <div className="sales-print-totals">
          <SalesTotals
            amounts={{ subtotal: record.subtotal, tax: record.tax, total }}
            showTax={record.taxRateBp !== null}
            taxRate={record.taxRateBp}
            balance={
              invoice && paymentStatus
                ? { paid: record.paid, outstanding: record.outstanding }
                : undefined
            }
          />
        </div>
      )}
      {record.notes && (
        <section className="sales-print-notes">
          <h2>{t("sales.notes")}</h2>
          <p>{record.notes}</p>
        </section>
      )}
      {invoice && (company.bankDetails || company.invoiceFooter) && (
        <footer className="sales-print-notes">
          {company.bankDetails && (
            <>
              <h2>{t("sales.company.bankDetails")}</h2>
              <p>{company.bankDetails}</p>
            </>
          )}
          {company.invoiceFooter && <p>{company.invoiceFooter}</p>}
        </footer>
      )}
      {delivery && (
        <div className="sales-print-signatures">
          <div>{t("sales.signature.sender")}</div>
          <div>{t("sales.signature.recipient")}</div>
        </div>
      )}
    </article>
  )
}
