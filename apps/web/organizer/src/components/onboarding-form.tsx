import { useEffect, useId, useRef, useState } from "react"
import type { FormEvent } from "react"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@kemxtri/ui/components/alert"
import { Button } from "@kemxtri/ui/components/button"
import { Checkbox } from "@kemxtri/ui/components/checkbox"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@kemxtri/ui/components/field"
import { Input } from "@kemxtri/ui/components/input"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n/en"
import {
  attachmentAccept,
  isRequiredOnboardingField,
  onboardingFields,
  requiredAttachments,
  validateAttachments,
  validateDraft,
  AttachmentRejected,
  StaleApplication,
} from "@/lib/onboarding"
import type {
  AttachmentIssues,
  AttachmentKind,
  DraftIssues,
  OnboardingDraft,
  OnboardingField,
  SelectedAttachments,
} from "@/lib/onboarding"
import { profileLimits } from "@/lib/profile"

const fieldLabels: Record<
  Exclude<OnboardingField, "name" | "taxId">,
  MessageKey
> = {
  email: "auth.email",
  address: "account.address",
  city: "onboarding.city",
  postalCode: "onboarding.postalCode",
  contactPhone: "onboarding.contactPhone",
  companyPhone: "onboarding.companyPhone",
  nib: "onboarding.nib",
  responsibleName: "onboarding.responsibleName",
  identityType: "onboarding.identityType",
  identityNumber: "onboarding.identityNumber",
  bankName: "onboarding.bankName",
  accountNumber: "onboarding.accountNumber",
}

const fieldLimits: Partial<Record<OnboardingField, number>> = {
  name: profileLimits.name,
  address: profileLimits.address,
  city: profileLimits.city,
  postalCode: profileLimits.postalCode,
  contactPhone: profileLimits.phone,
  companyPhone: profileLimits.phone,
  responsibleName: profileLimits.contactPerson,
  taxId: profileLimits.taxId,
}

const proofLabels: Record<AttachmentKind, readonly [MessageKey, MessageKey]> = {
  nib: ["onboarding.proofNib", "onboarding.proofNib"],
  identity: [
    "onboarding.proofPersonalIdentity",
    "onboarding.proofCompanyIdentity",
  ],
  bank: ["onboarding.proofPersonalBank", "onboarding.proofCompanyBank"],
  tax: ["onboarding.proofPersonalTax", "onboarding.proofCompanyTax"],
}

type OnboardingFormProps = {
  applicationId: string
  initialDraft: OnboardingDraft
  maxAttachmentBytes: number
  onPersist: (
    applicationId: string,
    draft: OnboardingDraft,
    files: SelectedAttachments,
    intent: "draft" | "submit"
  ) => Promise<ReadonlyArray<AttachmentKind>>
}

export function OnboardingForm(props: OnboardingFormProps) {
  return <OnboardingDraftFields key={props.applicationId} {...props} />
}

function OnboardingDraftFields({
  applicationId,
  initialDraft,
  maxAttachmentBytes,
  onPersist,
}: OnboardingFormProps) {
  const t = useT()
  const id = useId()
  const consent = useRef<HTMLElement>(null)
  const confirmation = useRef<HTMLParagraphElement>(null)
  const { kind } = initialDraft
  const personal = kind === "PERSONAL"
  const maxSize = t.bytes(maxAttachmentBytes)
  const [attachments, setAttachments] = useState(initialDraft.attachments)
  const [accessGranted, setAccessGranted] = useState(initialDraft.accessGranted)
  const [fieldIssues, setFieldIssues] = useState<DraftIssues>({})
  const [fileIssues, setFileIssues] = useState<AttachmentIssues>({})
  const [selectedFiles, setSelectedFiles] = useState<SelectedAttachments>({})
  const [busy, setBusy] = useState(false)
  const [status, setStatus] = useState<
    "saved" | "submitted" | "failed" | "conflict"
  >()

  useEffect(() => {
    if (status === "submitted") confirmation.current?.focus()
  }, [status])

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || status === "submitted") return
    const form = event.currentTarget
    const submitter = (event.nativeEvent as SubmitEvent).submitter
    const wantsSubmit = submitter?.getAttribute("value") === "submit"
    const data = new FormData(form)
    const draft: OnboardingDraft = {
      ...initialDraft,
      fields: Object.fromEntries(
        onboardingFields[kind].map((field) => [
          field,
          String(data.get(field) ?? "").trim(),
        ])
      ),
      accessGranted,
      attachments,
    }
    const files = { ...selectedFiles }
    const nextFieldIssues = wantsSubmit ? validateDraft(draft) : {}
    const nextFileIssues = validateAttachments(
      draft,
      files,
      maxAttachmentBytes,
      wantsSubmit
    )
    const firstFileIssue = requiredAttachments[kind].find(
      (proof) => nextFileIssues[proof]
    )
    const firstIssue =
      onboardingFields[kind].find((field) => nextFieldIssues[field]) ??
      (firstFileIssue && `proof-${firstFileIssue}`) ??
      (nextFieldIssues.accessGranted && "accessGranted")
    const intent = wantsSubmit && !firstIssue ? "submit" : "draft"

    setFieldIssues(nextFieldIssues)
    setFileIssues(nextFileIssues)
    setStatus(undefined)
    setBusy(true)
    for (const proof of requiredAttachments[kind]) {
      if (nextFileIssues[proof]) delete files[proof]
    }
    try {
      setAttachments(await onPersist(applicationId, draft, files, intent))
      const remaining = { ...selectedFiles }
      for (const proof of requiredAttachments[kind]) {
        if (!files[proof]) continue
        delete remaining[proof]
        const control = form.elements.namedItem(`proof-${proof}`)
        if (control instanceof HTMLInputElement) control.value = ""
      }
      setSelectedFiles(remaining)
      setStatus(intent === "submit" ? "submitted" : "saved")
    } catch (error) {
      if (error instanceof AttachmentRejected) {
        setFileIssues((previous) => ({
          ...previous,
          [error.kind]: error.issue,
        }))
        requestAnimationFrame(() =>
          document.getElementById(`${id}-proof-${error.kind}`)?.focus()
        )
      }
      setStatus(error instanceof StaleApplication ? "conflict" : "failed")
    } finally {
      setBusy(false)
      if (firstIssue) {
        requestAnimationFrame(() => {
          const control =
            firstIssue === "accessGranted"
              ? consent.current
              : document.getElementById(`${id}-${firstIssue}`)
          control?.focus()
        })
      }
    }
  }

  function selectAttachment(proof: AttachmentKind, file?: File) {
    setSelectedFiles((previous) => {
      const next = { ...previous }
      if (file) next[proof] = file
      else delete next[proof]
      return next
    })
    setFileIssues((previous) => ({ ...previous, [proof]: undefined }))
  }

  function clearFieldIssue(field: keyof DraftIssues) {
    setFieldIssues((previous) => {
      if (!previous[field]) return previous
      const next = { ...previous }
      delete next[field]
      return next
    })
  }

  if (status === "submitted") {
    return (
      <p role="status" ref={confirmation} tabIndex={-1}>
        {t("onboarding.submitted")}
      </p>
    )
  }

  return (
    <form
      className="flex max-w-2xl flex-col gap-6"
      method="post"
      onSubmit={save}
      noValidate
      autoComplete="off"
      aria-busy={busy}
    >
      <Alert role="region" aria-labelledby={`${id}-notice`}>
        <AlertTitle id={`${id}-notice`}>{t("onboarding.notice")}</AlertTitle>
        <AlertDescription>
          <p>{t("onboarding.purpose")}</p>
          <p>{t("onboarding.privateDraft")}</p>
          <p>{t("onboarding.access")}</p>
          <p>{t("onboarding.correction")}</p>
        </AlertDescription>
      </Alert>
      <FieldSet disabled={busy}>
        <FieldLegend>{t("onboarding.details")}</FieldLegend>
        <FieldGroup className="grid sm:grid-cols-2">
          {onboardingFields[kind].map((field) => {
            const inputId = `${id}-${field}`
            const issue = fieldIssues[field]
            let label: MessageKey
            if (field === "name")
              label = personal
                ? "onboarding.personalName"
                : "onboarding.companyName"
            else if (field === "taxId")
              label = personal
                ? "onboarding.personalTaxId"
                : "onboarding.companyTaxId"
            else label = fieldLabels[field]
            return (
              <Field
                key={field}
                data-invalid={!!issue}
                className={field === "address" ? "sm:col-span-2" : undefined}
              >
                <FieldLabel htmlFor={inputId}>{t(label)}</FieldLabel>
                <Input
                  id={inputId}
                  name={field}
                  defaultValue={initialDraft.fields[field]}
                  onChange={() => clearFieldIssue(field)}
                  maxLength={fieldLimits[field]}
                  type={
                    field === "email"
                      ? "email"
                      : field === "contactPhone" || field === "companyPhone"
                        ? "tel"
                        : "text"
                  }
                  inputMode={
                    field === "postalCode" ||
                    field === "nib" ||
                    field === "accountNumber"
                      ? "numeric"
                      : undefined
                  }
                  required={isRequiredOnboardingField(field)}
                  aria-invalid={!!issue}
                  aria-describedby={issue ? `${inputId}-error` : undefined}
                />
                {issue && (
                  <FieldError id={`${inputId}-error`}>
                    {t(`onboarding.field.${issue}`)}
                  </FieldError>
                )}
              </Field>
            )
          })}
        </FieldGroup>
      </FieldSet>
      <FieldSet disabled={busy}>
        <FieldLegend>{t("onboarding.attachments")}</FieldLegend>
        <FieldDescription id={`${id}-file-help`}>
          {t("onboarding.fileHelp", { maxSize })}
        </FieldDescription>
        <FieldGroup className="grid sm:grid-cols-2">
          {requiredAttachments[kind].map((proof) => {
            const inputId = `${id}-proof-${proof}`
            const label = proofLabels[proof][personal ? 0 : 1]
            const issue = fileIssues[proof]
            const stored = attachments.includes(proof)
            const descriptions = [`${id}-file-help`]
            if (stored) descriptions.push(`${inputId}-stored`)
            if (issue) descriptions.push(`${inputId}-error`)
            return (
              <Field key={proof} data-invalid={!!issue}>
                <FieldLabel htmlFor={inputId}>{t(label)}</FieldLabel>
                <Input
                  id={inputId}
                  name={`proof-${proof}`}
                  type="file"
                  accept={attachmentAccept}
                  onChange={(event) =>
                    selectAttachment(proof, event.currentTarget.files?.[0])
                  }
                  required={!stored}
                  aria-invalid={!!issue}
                  aria-describedby={descriptions.join(" ")}
                />
                {stored && (
                  <FieldDescription id={`${inputId}-stored`}>
                    {t("onboarding.fileSaved")}
                  </FieldDescription>
                )}
                {issue && (
                  <FieldError id={`${inputId}-error`}>
                    {t(`onboarding.file.${issue}`, { maxSize })}
                  </FieldError>
                )}
                {stored && selectedFiles[proof] && (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="self-start"
                    disabled={busy}
                    aria-label={t("onboarding.cancelReplacementFor", {
                      proof: t(label),
                    })}
                    onClick={() => {
                      const control = document.getElementById(inputId)
                      if (control instanceof HTMLInputElement) {
                        control.value = ""
                        control.focus()
                      }
                      selectAttachment(proof)
                    }}
                  >
                    {t("onboarding.cancelReplacement")}
                  </Button>
                )}
              </Field>
            )
          })}
        </FieldGroup>
      </FieldSet>
      <Field data-invalid={!!fieldIssues.accessGranted}>
        <Field orientation="horizontal">
          <Checkbox
            id={`${id}-accessGranted`}
            ref={consent}
            checked={accessGranted}
            onCheckedChange={(checked) => {
              setAccessGranted(checked)
              clearFieldIssue("accessGranted")
            }}
            disabled={busy}
            required
            aria-invalid={!!fieldIssues.accessGranted}
            aria-describedby={
              fieldIssues.accessGranted ? `${id}-access-error` : undefined
            }
          />
          <FieldLabel htmlFor={`${id}-accessGranted`}>
            {t("onboarding.consent")}
          </FieldLabel>
        </Field>
        {fieldIssues.accessGranted && (
          <FieldError id={`${id}-access-error`}>
            {t("onboarding.consentRequired")}
          </FieldError>
        )}
      </Field>
      <div className="flex flex-col gap-2 sm:flex-row sm:justify-end">
        <Button type="submit" value="draft" variant="outline" disabled={busy}>
          {t("onboarding.save")}
        </Button>
        <Button type="submit" value="submit" disabled={busy}>
          {t("onboarding.submit")}
        </Button>
      </div>
      {busy && (
        <p role="status" className="text-sm">
          {t("auth.busy")}
        </p>
      )}
      {!busy &&
        status &&
        (status === "failed" || status === "conflict" ? (
          <Alert variant="destructive">
            <AlertDescription>
              {t(status === "conflict" ? "onboarding.conflict" : "auth.failed")}
            </AlertDescription>
          </Alert>
        ) : (
          <p role="status" className="text-sm">
            {t(`onboarding.${status}`)}
          </p>
        ))}
    </form>
  )
}

export function OnboardingSummary({
  maskedTaxId,
  maskedAccountNumber,
}: {
  maskedTaxId: string
  maskedAccountNumber: string
}) {
  const t = useT()
  return (
    <section className="flex flex-col gap-3">
      <h2 className="font-heading text-2xl font-semibold">
        {t("onboarding.summary")}
      </h2>
      <dl className="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 text-sm">
        <dt>{t("account.taxId")}</dt>
        <dd className="text-right tabular-nums">{maskedTaxId}</dd>
        <dt>{t("onboarding.accountNumber")}</dt>
        <dd className="text-right tabular-nums">{maskedAccountNumber}</dd>
      </dl>
    </section>
  )
}
