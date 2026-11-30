import type { ChangeEvent } from "react"
import { useForm } from "@tanstack/react-form"
import { useQuery } from "@tanstack/react-query"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"

import { nextPartnerCodeQuery, useSavePartner } from "./queries"
import { partnerSchema } from "./schemas"
import type { PartnerValues } from "./schemas"
import { translate, useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"
import type {
  PartnerDto,
  PartnerInput,
  PartnerKind,
} from "@workspace/api-client"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"

const FORM_ID = "partner-form"

const fields: ReadonlyArray<{
  name: keyof PartnerValues
  label: MessageKey
  required?: boolean
  multiline?: boolean
  inputMode?: "email" | "tel" | "numeric"
}> = [
  { name: "code", label: "partners.code", required: true },
  { name: "name", label: "common.name", required: true },
  { name: "contactPerson", label: "partners.contactPerson" },
  { name: "phone", label: "partners.phone", inputMode: "tel" },
  { name: "email", label: "partners.email", inputMode: "email" },
  { name: "city", label: "partners.city" },
  { name: "taxId", label: "partners.taxId" },
  {
    name: "paymentTermsDays",
    label: "partners.paymentTermsDays",
    inputMode: "numeric",
  },
  { name: "address", label: "partners.address", multiline: true },
  { name: "notes", label: "partners.notes", multiline: true },
]

export function PartnerDialog({
  kind,
  partner,
  onClose,
}: {
  kind: PartnerKind
  partner: PartnerDto | null
  onClose: () => void
}) {
  const t = useT()
  const nextCode = useQuery({
    ...nextPartnerCodeQuery(kind),
    enabled: !partner,
  })
  const save = useSavePartner(kind)
  const isCustomer = kind === "customer"
  const addLabel = t(
    isCustomer ? "partners.addCustomer" : "partners.addSupplier"
  )
  const ready = !!partner || nextCode.isFetchedAfterMount

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !save.isPending) onClose()
      }}
    >
      <DialogContent
        showCloseButton={false}
        className="max-h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)_auto] sm:max-w-2xl"
      >
        <DialogHeader>
          <DialogTitle>
            {partner
              ? t(
                  isCustomer ? "partners.editCustomer" : "partners.editSupplier"
                )
              : addLabel}
          </DialogTitle>
          <DialogDescription>
            {t("partners.dialogDescription")}
          </DialogDescription>
        </DialogHeader>
        <div className="-m-1 overflow-y-auto p-1">
          {ready ? (
            <PartnerForm
              defaultValues={{
                code: partner?.code ?? nextCode.data ?? "",
                name: partner?.name ?? "",
                contactPerson: partner?.contactPerson ?? "",
                phone: partner?.phone ?? "",
                email: partner?.email ?? "",
                address: partner?.address ?? "",
                city: partner?.city ?? "",
                taxId: partner?.taxId ?? "",
                paymentTermsDays: String(partner?.paymentTermsDays ?? 0),
                notes: partner?.notes ?? "",
              }}
              codeHint={
                !partner && nextCode.error
                  ? commandErrorMessage(nextCode.error)
                  : undefined
              }
              serverError={save.error}
              pending={save.isPending}
              onFieldChange={(name) => {
                if (fieldError(save.error, name)) save.reset()
              }}
              onSubmit={(input) =>
                save.mutate(
                  {
                    id: partner?.id,
                    input: {
                      ...input,
                      expectedVersion: partner?.version ?? null,
                    },
                  },
                  {
                    onSuccess: () => {
                      toast.success(translate("common.saved"))
                      onClose()
                    },
                  }
                )
              }
            />
          ) : (
            <p
              role="status"
              className="flex items-center gap-2 text-muted-foreground"
            >
              <Spinner />
              {t("partners.loadingCode")}
            </p>
          )}
        </div>
        <DialogFooter>
          <DialogClose
            render={<Button variant="outline" disabled={save.isPending} />}
          >
            {t("common.cancel")}
          </DialogClose>
          <Button
            type="submit"
            form={FORM_ID}
            disabled={!ready || save.isPending}
          >
            {save.isPending && <Spinner data-icon="inline-start" />}
            {partner ? t("common.save") : addLabel}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function PartnerForm({
  defaultValues,
  codeHint,
  serverError,
  pending,
  onFieldChange,
  onSubmit,
}: {
  defaultValues: PartnerValues
  codeHint?: string
  serverError: unknown
  pending: boolean
  onFieldChange: (name: keyof PartnerValues) => void
  onSubmit: (input: PartnerInput) => void
}) {
  const t = useT()
  const form = useForm({
    defaultValues,
    validators: { onChange: partnerSchema, onSubmit: partnerSchema },
    onSubmit: ({ value }) => onSubmit(partnerSchema.parse(value)),
  })
  const isFieldError =
    isCommandError(serverError) &&
    "field" in serverError &&
    fields.some(({ name }) => name === serverError.field)
  const formError =
    serverError && !isFieldError ? commandErrorMessage(serverError) : undefined

  return (
    <form
      id={FORM_ID}
      noValidate
      onSubmit={(event) => {
        event.preventDefault()
        void form.handleSubmit()
      }}
    >
      <FieldGroup className="grid gap-x-4 gap-y-3 sm:grid-cols-2">
        {fields.map(({ name, label, required, multiline, inputMode }) => (
          <form.Field key={name} name={name}>
            {(field) => {
              const id = FORM_ID + "-" + name
              const server = fieldError(serverError, name)
              const meta = field.state.meta
              const invalid = (meta.isTouched && !meta.isValid) || !!server
              const hint =
                name === "code" && !field.state.value ? codeHint : undefined
              const errorId = invalid ? id + "-error" : undefined
              const hintId = hint ? id + "-hint" : undefined
              const control = {
                id,
                name,
                value: field.state.value,
                required,
                disabled: pending,
                "aria-invalid": invalid,
                "aria-describedby":
                  [errorId, hintId].filter(Boolean).join(" ") || undefined,
                onBlur: field.handleBlur,
                onChange: (
                  event: ChangeEvent<HTMLInputElement | HTMLTextAreaElement>
                ) => {
                  field.handleChange(event.target.value)
                  onFieldChange(name)
                },
              }
              return (
                <Field data-invalid={invalid} data-disabled={pending}>
                  <FieldLabel htmlFor={id}>{t(label)}</FieldLabel>
                  {multiline ? (
                    <Textarea {...control} rows={2} />
                  ) : (
                    <Input
                      {...control}
                      autoComplete="off"
                      autoFocus={
                        name === (defaultValues.code ? "name" : "code")
                      }
                      inputMode={inputMode}
                      className={name === "code" ? "font-mono" : undefined}
                    />
                  )}
                  {hint && (
                    <FieldDescription id={hintId}>{hint}</FieldDescription>
                  )}
                  {invalid && (
                    <FieldError
                      id={errorId}
                      errors={meta.isTouched ? meta.errors : undefined}
                    >
                      {server}
                    </FieldError>
                  )}
                </Field>
              )
            }}
          </form.Field>
        ))}
        {formError && (
          <FieldError className="sm:col-span-2">{formError}</FieldError>
        )}
      </FieldGroup>
    </form>
  )
}
