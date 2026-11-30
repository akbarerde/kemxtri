import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"

import { companyQuery } from "@/features/sales/print/company-query"
import { useSalesMutation } from "@/features/sales/queries"
import { useT } from "@/lib/i18n"
import { api } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"
import type { SalesCompany } from "@workspace/api-client"

import { SettingsSection } from "./settings-section"
import { useIsOwner } from "@/lib/role"

const fields = [
  { key: "name", max: 80, multiline: false },
  { key: "phone", max: 30, multiline: false },
  { key: "email", max: 120, multiline: false },
  { key: "taxId", max: 30, multiline: false },
  { key: "address", max: 240, multiline: true },
  { key: "bankDetails", max: 500, multiline: true },
  { key: "invoiceFooter", max: 500, multiline: true },
] as const satisfies ReadonlyArray<{
  key: keyof SalesCompany
  max: number
  multiline: boolean
}>

/** Loads on its own so a Company failure never blocks Settings → Data (restore). */
export function CompanySection() {
  const t = useT()
  const { data, error } = useQuery(companyQuery)
  if (data) return <CompanyForm key={JSON.stringify(data)} company={data} />
  return (
    <SettingsSection
      id="company"
      title={t("sales.company.title")}
      description={t("sales.company.description")}
    >
      <div className="flex items-center gap-2 p-5 text-sm text-muted-foreground">
        {error ? (
          <span className="text-destructive">{commandErrorMessage(error)}</span>
        ) : (
          <Spinner />
        )}
      </div>
    </SettingsSection>
  )
}

function CompanyForm({ company }: { company: SalesCompany }) {
  const t = useT()
  const [draft, setDraft] = useState(company)
  const save = useSalesMutation<unknown>()
  const isOwner = useIsOwner()
  const dirty = fields.some(({ key }) => company[key] !== draft[key])

  return (
    <SettingsSection
      id="company"
      title={t("sales.company.title")}
      description={t("sales.company.description")}
    >
      <form
        className="flex flex-col gap-4 p-5"
        onSubmit={(event) => {
          event.preventDefault()
          if (dirty && !save.isPending)
            save.mutate(() => api.salesSaveCompany(draft), {
              onSuccess: () => toast.success(t("common.saved")),
            })
        }}
      >
        <FieldGroup className="grid gap-4 sm:grid-cols-2">
          {fields.map(({ key, max, multiline }) => {
            const Control = multiline ? Textarea : Input
            const id = `company-${key}`
            return (
              <Field
                key={key}
                className={multiline ? "sm:col-span-2" : undefined}
              >
                <FieldLabel htmlFor={id}>
                  {t(`sales.company.${key}`)}
                </FieldLabel>
                <Control
                  id={id}
                  value={draft[key]}
                  maxLength={max}
                  inputMode={
                    key === "email"
                      ? "email"
                      : key === "phone"
                        ? "tel"
                        : undefined
                  }
                  disabled={save.isPending || !isOwner}
                  onChange={(event) =>
                    setDraft({ ...draft, [key]: event.target.value })
                  }
                />
              </Field>
            )
          })}
        </FieldGroup>
        {isOwner && (
          <div className="flex justify-end">
            <Button type="submit" disabled={!dirty || save.isPending}>
              {save.isPending && <Spinner data-icon="inline-start" />}
              {t("common.save")}
            </Button>
          </div>
        )}
      </form>
    </SettingsSection>
  )
}
