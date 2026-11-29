import { useState } from "react"
import type { ReactNode } from "react"
import { IconChevronDown } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Card,
  CardContent,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"

import { useT } from "@/lib/i18n"
import type {
  CustomerSnapshot,
  SalesDocumentDto_Serialize as SalesDocumentDto,
} from "@/lib/ipc/bindings"

import { CustomerPicker } from "./customer-picker"
import { salesDate, snapshotLabel } from "./documents"
import type { Draft } from "./draft-data"
import { ProjectPicker } from "./project-picker"

export function DocumentDetails({
  document,
  draft,
  busy,
  onChange,
}: {
  document: SalesDocumentDto
  draft: Draft | null
  busy: boolean
  onChange: (patch: Partial<Draft>) => void
}) {
  const t = useT()
  const [picker, setPicker] = useState(false)
  const { customer, project, projectDeleted, kind, date } = document.summary
  const canPickCustomer = draft !== null && document.sourceId === null

  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("sales.details")}</CardTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {draft ? (
          <FieldGroup className="grid items-start gap-4 sm:grid-cols-2">
            <Field>
              <FieldLabel
                htmlFor={canPickCustomer ? "sales-customer" : undefined}
              >
                {t("sales.customer")}
              </FieldLabel>
              {canPickCustomer ? (
                <Button
                  id="sales-customer"
                  disabled={busy}
                  variant="outline"
                  className="h-auto min-h-8 w-full justify-between whitespace-normal"
                  onClick={() => setPicker(true)}
                >
                  <span className="min-w-0 text-left wrap-anywhere">
                    {draft.customer.name}
                  </span>
                  <IconChevronDown data-icon="inline-end" />
                </Button>
              ) : (
                <CustomerDetails customer={draft.customer} />
              )}
              {canPickCustomer && (
                <p className="font-mono text-xs text-muted-foreground">
                  {draft.customer.code}
                </p>
              )}
            </Field>
            <DateField
              id="sales-date"
              label={t("sales.date")}
              value={draft.date}
              disabled={busy}
              onChange={(value) => onChange({ date: value })}
            />
            {kind === "quotation" && (
              <DateField
                id="sales-valid-until"
                label={t("sales.validUntil")}
                value={draft.validUntil}
                disabled={busy}
                onChange={(value) => onChange({ validUntil: value })}
              />
            )}
            {kind === "invoice" && (
              <DateField
                id="sales-due-date"
                label={t("sales.dueDate")}
                value={draft.dueDate}
                disabled={busy}
                onChange={(value) => onChange({ dueDate: value })}
              />
            )}
            {kind === "order" && (
              <Field>
                <FieldLabel htmlFor="sales-project">
                  {t("sales.project")}
                </FieldLabel>
                <ProjectPicker
                  value={draft.projectId}
                  existing={project}
                  deleted={projectDeleted}
                  disabled={busy}
                  onChange={(projectId) =>
                    onChange({
                      projectId,
                      lines: draft.lines.map((line) => ({
                        ...line,
                        wristband: null,
                        wristbandDeleted: false,
                      })),
                    })
                  }
                />
              </Field>
            )}
          </FieldGroup>
        ) : (
          <dl className="grid grid-cols-2 items-start gap-4 text-sm">
            <Detail label={t("sales.customer")}>
              <CustomerDetails customer={customer} />
            </Detail>
            <Detail label={t("sales.date")}>{salesDate(t, date)}</Detail>
            {document.validUntil && (
              <Detail label={t("sales.validUntil")}>
                {salesDate(t, document.validUntil)}
              </Detail>
            )}
            {document.dueDate && (
              <Detail label={t("sales.dueDate")}>
                {salesDate(t, document.dueDate)}
              </Detail>
            )}
            {project && (
              <Detail label={t("sales.project")}>
                {snapshotLabel(t, project.name, projectDeleted)}
              </Detail>
            )}
            {document.method && (
              <Detail label={t("sales.method")}>
                {t(`sales.method.${document.method}`)}
              </Detail>
            )}
            {document.reference && (
              <Detail label={t("sales.reference")}>{document.reference}</Detail>
            )}
          </dl>
        )}
      </CardContent>
      {picker && draft && (
        <CustomerPicker
          selected={draft.customer.id}
          title={t("sales.chooseCustomer")}
          submitLabel={t("sales.useCustomer")}
          busy={busy}
          onClose={() => setPicker(false)}
          onSelect={(next) => {
            onChange({ customer: next })
            setPicker(false)
          }}
        />
      )}
    </Card>
  )
}

function CustomerDetails({ customer }: { customer: CustomerSnapshot }) {
  const t = useT()
  return (
    <div className="flex min-w-0 flex-col gap-0.5 text-sm wrap-anywhere">
      <span className="font-medium">{customer.name}</span>
      <span className="font-mono text-xs text-muted-foreground">
        {customer.code}
      </span>
      {(customer.address || customer.city) && (
        <span className="whitespace-pre-line text-muted-foreground">
          {[customer.address, customer.city].filter(Boolean).join(", ")}
        </span>
      )}
      {customer.taxId && (
        <span className="text-muted-foreground">
          {t("sales.customerTaxId", { id: customer.taxId })}
        </span>
      )}
    </div>
  )
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
      <dt className="text-muted-foreground">{label}</dt>
      <dd>{children}</dd>
    </div>
  )
}

export function DateField({
  id,
  label,
  value,
  disabled,
  onChange,
}: {
  id: string
  label: string
  value: string
  disabled: boolean
  onChange: (value: string) => void
}) {
  return (
    <Field>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      <Input
        id={id}
        type="date"
        min="0001-01-01"
        max="9999-12-31"
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      />
    </Field>
  )
}
