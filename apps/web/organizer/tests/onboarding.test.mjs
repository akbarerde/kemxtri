import assert from "node:assert/strict"
import { test } from "node:test"
import {
  draftFromProfile,
  maskOnboardingNumber,
  requiredAttachments,
  validateAttachments,
  validateDraft,
} from "../src/lib/onboarding.ts"

const legacy = {
  address: "Jalan Uji",
  city: "Kota Uji",
  postalCode: "01234",
  phone: "021 555 ext. 7",
  version: 0,
  taxId: "SYNTHETIC-LEGACY-TAX",
}

const maxBytes = 1024
const proof = (kind) =>
  new File(["Dokumen fixture sintetis"], `bukti-${kind}.pdf`, {
    type: "application/pdf",
  })

function completeDraft(kind) {
  const draft = draftFromProfile(kind, legacy, "pemohon@example.test")
  return {
    ...draft,
    accessGranted: true,
    fields: {
      ...draft.fields,
      name: kind === "PERSONAL" ? "Pemohon Uji" : "Perseroan Uji",
      identityType: "Paspor",
      identityNumber: "SYNTHETIC-ID",
      taxId: "00.000.000.0-000.123",
      bankName: "Bank Uji",
      accountNumber: "0000004567",
      ...(kind === "ORGANIZATION" && {
        nib: "0000000000789",
        companyPhone: "+62 000-0010",
        responsibleName: "Penanggung Jawab Uji",
      }),
    },
  }
}

test("legacy contact and version seed either draft once", () => {
  for (const kind of ["PERSONAL", "ORGANIZATION"]) {
    const draft = draftFromProfile(kind, legacy)
    assert.deepEqual(draft.fields, {
      address: legacy.address,
      city: legacy.city,
      postalCode: legacy.postalCode,
      contactPhone: legacy.phone,
      email: undefined,
    })
    assert.equal(draft.profileVersion, 0)
    assert.equal(draft.accessGranted, false)
    assert.deepEqual(draft.attachments, [])
  }
})

test("Personal needs consent and NPWP proof even when the tax number is supplied", () => {
  const draft = completeDraft("PERSONAL")
  assert.deepEqual(validateDraft(draft), {})
  assert.equal(
    validateDraft({ ...draft, accessGranted: false }).accessGranted,
    "required"
  )
  const selected = { identity: proof("identity"), bank: proof("bank") }
  assert.deepEqual(validateAttachments(draft, selected, maxBytes, false), {})
  assert.deepEqual(validateAttachments(draft, selected, maxBytes, true), {
    tax: "missing",
  })
  assert.deepEqual(
    validateAttachments(
      { ...draft, attachments: ["identity", "bank"] },
      { tax: proof("tax") },
      maxBytes,
      true
    ),
    {}
  )
})

test("Organization requires a company phone separate from contact phone and NIB", () => {
  const draft = completeDraft("ORGANIZATION")
  assert.deepEqual(validateDraft(draft), {})
  draft.fields.companyPhone = " "
  assert.deepEqual(validateDraft(draft), { companyPhone: "required" })
  draft.fields.companyPhone = "office"
  draft.fields.nib = "NIB-001"
  assert.deepEqual(validateDraft(draft), {
    companyPhone: "format",
    nib: "format",
  })
})

test("every Organization proof is independently required for submit", () => {
  const draft = completeDraft("ORGANIZATION")
  const proofs = ["nib", "identity", "bank", "tax"]
  assert.deepEqual(requiredAttachments.ORGANIZATION, proofs)
  for (const missing of proofs) {
    const otherProofs = proofs.filter((kind) => kind !== missing)
    assert.deepEqual(
      validateAttachments(
        { ...draft, attachments: otherProofs },
        {},
        maxBytes,
        true
      ),
      { [missing]: "missing" }
    )
  }
  assert.deepEqual(
    validateAttachments({ ...draft, attachments: proofs }, {}, maxBytes, true),
    {}
  )
})

test("attachment checks distinguish empty, oversized and unsupported files", () => {
  const draft = {
    ...completeDraft("PERSONAL"),
    attachments: ["identity", "bank", "tax"],
  }
  const selected = {
    identity: new File([], "empty.pdf", { type: "application/pdf" }),
    bank: new File([new Uint8Array(maxBytes + 1)], "large.png", {
      type: "image/png",
    }),
    tax: new File(["fixture"], "wrong-type.pdf", { type: "text/html" }),
  }
  const expected = { identity: "empty", bank: "tooLarge", tax: "unsupported" }
  assert.deepEqual(
    validateAttachments(draft, selected, maxBytes, false),
    expected
  )
  assert.deepEqual(
    validateAttachments(draft, selected, maxBytes, true),
    expected
  )
  assert.deepEqual(
    validateAttachments(
      draft,
      { tax: new File([new Uint8Array(maxBytes)], "tax.PDF") },
      maxBytes,
      true
    ),
    {}
  )
})

test("tax and account summaries show at most four trailing characters", () => {
  const { taxId, accountNumber } = completeDraft("PERSONAL").fields
  assert.equal(maskOnboardingNumber(taxId), "••••0123")
  assert.equal(maskOnboardingNumber(accountNumber), "••••4567")
  assert.equal(maskOnboardingNumber(" 001 "), "••••")
  assert.equal(maskOnboardingNumber("0001"), "••••")
  assert.equal(maskOnboardingNumber(" - "), "")
})
