import type { StoredProfile } from "./profile"

export type OrganizerKind = "PERSONAL" | "ORGANIZATION"

const contactFields = [
  "name",
  "email",
  "address",
  "city",
  "postalCode",
  "contactPhone",
] as const
const companyFields = ["nib", "companyPhone", "responsibleName"] as const
const verificationFields = [
  "identityType",
  "identityNumber",
  "taxId",
  "bankName",
  "accountNumber",
] as const

export const onboardingFields = {
  PERSONAL: [...contactFields, ...verificationFields],
  ORGANIZATION: [...contactFields, ...companyFields, ...verificationFields],
} as const

export const requiredAttachments = {
  PERSONAL: ["identity", "bank", "tax"],
  ORGANIZATION: ["nib", "identity", "bank", "tax"],
} as const

export type OnboardingField = (typeof onboardingFields.ORGANIZATION)[number]
export type AttachmentKind = (typeof requiredAttachments.ORGANIZATION)[number]

export type OnboardingDraft = {
  kind: OrganizerKind
  fields: Partial<Record<OnboardingField, string>>
  profileVersion?: number
  accessGranted: boolean
  attachments: ReadonlyArray<AttachmentKind>
}

export function draftFromProfile(
  kind: OrganizerKind,
  profile: Pick<
    StoredProfile,
    "address" | "city" | "postalCode" | "phone" | "version"
  >,
  verifiedEmail?: string
): OnboardingDraft {
  return {
    kind,
    fields: {
      address: profile.address,
      city: profile.city,
      postalCode: profile.postalCode,
      contactPhone: profile.phone,
      email: verifiedEmail,
    },
    profileVersion: profile.version,
    accessGranted: false,
    attachments: [],
  }
}

export type DraftIssue = "required" | "format"
export type DraftIssues = Partial<
  Record<OnboardingField | "accessGranted", DraftIssue>
>

const optionalFields = new Set<OnboardingField>([
  "city",
  "postalCode",
  "contactPhone",
])

export function isRequiredOnboardingField(field: OnboardingField) {
  return !optionalFields.has(field)
}

const fieldFormats: Partial<Record<OnboardingField, RegExp>> = {
  email: /^[^\s@]+@[^\s@]+\.[^\s@]+$/,
  postalCode: /^\d{5}$/,
  companyPhone: /^\+?(?=[\d ()-]*\d)[\d ()-]+$/,
  nib: /^\d+$/,
  taxId: /^(?=[\d .-]*\d)[\d .-]+$/,
  accountNumber: /^(?=[\d -]*\d)[\d -]+$/,
}

export function validateDraft(draft: OnboardingDraft): DraftIssues {
  const issues: DraftIssues = {}
  for (const field of onboardingFields[draft.kind]) {
    const value = draft.fields[field]?.trim()
    if (!value && isRequiredOnboardingField(field)) issues[field] = "required"
    else if (value && fieldFormats[field]?.test(value) === false)
      issues[field] = "format"
  }
  if (!draft.accessGranted) issues.accessGranted = "required"
  return issues
}

const acceptedTypes: Readonly<Record<string, string>> = {
  pdf: "application/pdf",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  png: "image/png",
}

/** The media type a file name stands for, if it is one of the accepted formats. */
export function attachmentMediaType(name: string) {
  const extension = name.match(/\.([a-z]+)$/i)?.[1].toLowerCase()
  return extension && Object.hasOwn(acceptedTypes, extension)
    ? acceptedTypes[extension]
    : undefined
}

/** Core refused one proof and said why, so the form can show it on that proof. */
export class AttachmentRejected extends Error {
  readonly kind: AttachmentKind
  readonly issue: AttachmentIssue
  constructor(kind: AttachmentKind, issue: AttachmentIssue) {
    super(`Attachment ${kind} was refused (${issue})`)
    this.kind = kind
    this.issue = issue
  }
}

/** Another window saved or submitted first, so this editor's version is stale. */
export class StaleApplication extends Error {
  constructor() {
    super("The application changed since it was loaded")
  }
}

export const attachmentAccept = Object.keys(acceptedTypes)
  .map((extension) => `.${extension}`)
  .join(",")
export type AttachmentIssue =
  "missing" | "empty" | "tooLarge" | "unsupported" | "invalid"
export type SelectedAttachments = Partial<Record<AttachmentKind, File>>
export type AttachmentIssues = Partial<Record<AttachmentKind, AttachmentIssue>>

export function validateAttachments(
  draft: OnboardingDraft,
  selected: SelectedAttachments,
  maxBytes: number,
  submitting: boolean
): AttachmentIssues {
  const issues: AttachmentIssues = {}
  for (const kind of requiredAttachments[draft.kind]) {
    const file = selected[kind]
    if (!file) {
      if (submitting && !draft.attachments.includes(kind))
        issues[kind] = "missing"
      continue
    }
    const mediaType = attachmentMediaType(file.name)

    if (file.size === 0) issues[kind] = "empty"
    else if (file.size > maxBytes) issues[kind] = "tooLarge"
    else if (!mediaType || (file.type && file.type !== mediaType))
      issues[kind] = "unsupported"
  }
  return issues
}

export function maskOnboardingNumber(value: string) {
  const characters = [...value.replace(/[^\p{L}\p{N}]/gu, "")]
  if (!characters.length) return ""
  return `••••${characters.length > 4 ? characters.slice(-4).join("") : ""}`
}
