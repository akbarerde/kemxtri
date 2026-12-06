import assert from "node:assert/strict"
import { test } from "node:test"
import { AttachmentRejected, StaleApplication } from "../src/lib/onboarding.ts"
import { persistOnboarding } from "../src/lib/onboarding-application.ts"
import {
  VerificationError,
  applicationScope,
  coreTransport,
  correctionOf,
  parseForm,
  snapshotOf,
} from "../src/lib/verification.ts"

const ORG = "20000000-0000-4000-8000-000000000001"
const APP = "30000000-0000-4000-8000-000000000001"
const DOC = "40000000-0000-4000-8000-000000000001"
const fields = Object.fromEntries(
  [
    "name",
    "email",
    "address",
    "city",
    "postalCode",
    "contactPhone",
    "companyPhone",
    "nib",
    "responsibleName",
    "identityType",
    "identityNumber",
    "taxId",
    "bankName",
    "accountNumber",
  ].map((field) => [field, ""])
)
const core = (changes = {}) => ({
  organizerId: ORG,
  applicationId: APP,
  kind: "personal",
  status: "draft",
  version: 0,
  editable: true,
  fields,
  profileVersion: null,
  accessGranted: false,
  documents: [],
  contact: null,
  submission: null,
  maxAttachmentBytes: 1024,
  ...changes,
})
const round = {
  round: 1,
  submittedAt: "2026-07-03T20:00:00+07:00",
  reviewDueAt: "2026-07-08T20:00:00+07:00",
  maskedTaxId: "****0123",
  maskedAccountNumber: "****4567",
}
const json = (body, status = 200) =>
  new Response(JSON.stringify(body), { status })

/** A fetch that answers in order and remembers what it was asked. */
function script(...answers) {
  const calls = []
  const send = async (url, init = {}) => {
    calls.push({ url, ...init })
    const answer = answers.shift()
    if (!answer) throw new Error(`unexpected request to ${url}`)
    return typeof answer === "function" ? answer(init) : answer
  }
  return { send, calls }
}

test("Core answers are accepted only in their exact shape", () => {
  assert.equal(parseForm(core()).kind, "personal")
  for (const broken of [
    null,
    [],
    core({ kind: "company" }),
    core({ status: "done" }),
    core({ organizerId: "not-a-uuid" }),
    core({ version: -1 }),
    core({ maxAttachmentBytes: 0 }),
    core({ documents: [{ id: DOC, kind: "passport" }] }),
    core({ fields: { ...fields, taxId: 5 } }),
    core({ editable: "yes" }),
  ]) {
    assert.throws(() => parseForm(broken), VerificationError)
  }
})

test("a new draft starts from the owner's contact, a saved one from its answers", () => {
  const contact = {
    address: "Jalan Fixture 1",
    city: "Fixture City",
    postalCode: "00001",
    phone: "SYNTH-PHONE-A",
    profileVersion: 7,
  }
  const fresh = snapshotOf(
    parseForm(core({ contact })),
    "user-1",
    "a@example.test"
  )
  assert.equal(fresh.status, "draft")
  assert.equal(fresh.draft, undefined)
  assert.deepEqual(fresh.contact, contact)
  assert.equal(fresh.verifiedEmail, "a@example.test")
  assert.equal(fresh.maxAttachmentBytes, 1024)

  const saved = snapshotOf(
    parseForm(
      core({
        version: 2,
        fields: { ...fields, name: "Fixture Person", companyPhone: "ignored" },
        accessGranted: true,
        profileVersion: 7,
        documents: [{ id: DOC, kind: "identity" }],
      })
    ),
    "user-1",
    "a@example.test"
  )
  assert.equal(saved.draft.fields.name, "Fixture Person")
  assert.equal(
    "companyPhone" in saved.draft.fields,
    false,
    "Personal has no company phone"
  )
  assert.deepEqual(
    [
      saved.draft.accessGranted,
      saved.draft.attachments,
      saved.draft.profileVersion,
    ],
    [true, ["identity"], 7]
  )
})

test("a submitted application shows its round, and a legacy one only its status", () => {
  const submitted = parseForm(
    core({
      status: "under_review",
      editable: false,
      version: 3,
      submission: round,
    })
  )
  const view = snapshotOf(submitted, "user-1", "a@example.test")
  assert.equal(view.status, "submitted")
  assert.equal(view.applicationStatus, "under_review")
  assert.equal(view.maskedTaxId, "****0123")
  assert.equal(
    snapshotOf(
      parseForm(core({ status: "approved", editable: false })),
      "u",
      "e"
    ),
    undefined
  )
  // A correction request reopens the form and keeps what was saved.
  const revision = snapshotOf(
    parseForm(
      core({ status: "revision_required", version: 4, submission: round })
    ),
    "u",
    "e"
  )
  assert.equal(revision.status, "draft")
})

test("a round result reaches the applicant, and an older Core simply has none", () => {
  const decided = {
    ...round,
    outcome: "revision_required",
    reason: "Upload a sharper tax card.",
    decidedAt: "2026-07-06T10:00:00+07:00",
  }
  const revision = parseForm(
    core({
      status: "revision_required",
      version: 4,
      submission: decided,
      rounds: [decided],
    })
  )
  assert.deepEqual(correctionOf(revision), {
    outcome: "revision_required",
    reason: "Upload a sharper tax card.",
    decidedAt: "2026-07-06T10:00:00+07:00",
  })
  const approved = { ...decided, outcome: "approved", reason: "Complete." }
  const view = snapshotOf(
    parseForm(
      core({
        status: "approved",
        editable: false,
        submission: approved,
        rounds: [approved],
      })
    ),
    "u",
    "e"
  )
  assert.equal(view.decision.outcome, "approved")
  assert.equal(view.decision.reason, "Complete.")
  // A Core without round results has no decision and no rounds, and still parses.
  const old = parseForm(
    core({ status: "under_review", editable: false, submission: round })
  )
  assert.equal(old.submission.decision, null)
  assert.deepEqual(old.rounds, [])
  assert.equal(correctionOf(old), null)
  assert.throws(
    () =>
      parseForm(
        core({
          submission: { ...round, outcome: "maybe", reason: "", decidedAt: "" },
        })
      ),
    VerificationError
  )
})

test("saving sends the version Core gave, then each proof, and reports only stored proofs", async () => {
  const form = parseForm(
    core({ version: 1, documents: [{ id: DOC, kind: "tax" }] })
  )
  const scope = applicationScope(form, "user-1")
  const { send, calls } = script(
    json(core({ version: 2, documents: [{ id: DOC, kind: "tax" }] })),
    json({ id: "40000000-0000-4000-8000-000000000002", kind: "identity" }, 201),
    json(core({ version: 3, documents: [{ id: DOC, kind: "tax" }] }))
  )
  const transport = coreTransport(form, send)
  const draft = {
    kind: "PERSONAL",
    fields: { name: "Fixture Person" },
    accessGranted: true,
    attachments: ["tax"],
    profileVersion: 7,
  }
  const file = new File([new Uint8Array([1, 2, 3])], "id.png", {
    type: "image/png",
  })

  const first = await persistOnboarding(transport, {
    scope,
    draft,
    files: { identity: file },
    intent: "draft",
  })
  assert.deepEqual(first.attachments.toSorted(), ["identity", "tax"])
  assert.equal(calls[0].method, "PATCH")
  assert.equal(calls[0].url, `/api/v1/organizers/${ORG}/verification`)
  assert.deepEqual(JSON.parse(calls[0].body), {
    applicationId: APP,
    version: 1,
    fields: { name: "Fixture Person" },
    accessGranted: true,
    profileVersion: 7,
  })
  assert.equal(calls[1].method, "PUT")
  assert.equal(
    calls[1].url,
    `/api/v1/organizers/${ORG}/verification/documents/identity?applicationId=${APP}`
  )
  assert.equal(calls[1].headers["Content-Type"], "image/png")
  assert.ok(
    calls.every(
      (call) => call.credentials === "same-origin" && call.redirect === "error"
    )
  )

  // The next save names the version the last answer carried.
  await persistOnboarding(transport, {
    scope,
    draft,
    files: {},
    intent: "draft",
  })
  assert.equal(JSON.parse(calls[2].body).version, 2)
})

test("a submission is confirmed only by a recorded round", async () => {
  const form = parseForm(core({ version: 1 }))
  const scope = applicationScope(form, "user-1")
  const draft = {
    kind: "PERSONAL",
    fields: {},
    accessGranted: true,
    attachments: [],
  }
  const done = script(
    json(core({ version: 2 })),
    json(
      core({
        status: "submitted",
        editable: false,
        version: 2,
        submission: round,
      })
    )
  )
  const result = await persistOnboarding(coreTransport(form, done.send), {
    scope,
    draft,
    files: {},
    intent: "submit",
  })
  assert.deepEqual(
    [result.status, result.maskedAccountNumber, result.reviewDueAt],
    ["submitted", "****4567", round.reviewDueAt]
  )
  assert.equal(
    done.calls[1].url,
    `/api/v1/organizers/${ORG}/submit-verification`
  )
  assert.deepEqual(JSON.parse(done.calls[1].body), { applicationId: APP })

  // A refusal, a missing round or a lost answer never shows a summary.
  for (const second of [
    json({ key: "error.organizer.incomplete", params: {} }, 422),
    json(core({ status: "submitted", editable: false, submission: null })),
    () => Promise.reject(new Error("offline")),
  ]) {
    const attempt = script(json(core({ version: 2 })), second)
    await assert.rejects(
      persistOnboarding(coreTransport(form, attempt.send), {
        scope,
        draft,
        files: {},
        intent: "submit",
      })
    )
  }
})

test("Core's reason for refusing a proof lands on that proof", async () => {
  const form = parseForm(core())
  const scope = applicationScope(form, "user-1")
  const draft = {
    kind: "PERSONAL",
    fields: {},
    accessGranted: false,
    attachments: [],
  }
  const file = new File([new Uint8Array([1])], "id.pdf", {
    type: "application/pdf",
  })
  for (const [answer, issue] of [
    [json({ key: "error.organizer.document.empty" }, 422), "empty"],
    [json({ key: "error.organizer.document.unsupported" }, 422), "unsupported"],
    [json({ key: "error.organizer.document.invalid" }, 422), "invalid"],
    [json({ key: "error.organizer.document.tooLarge" }, 413), "tooLarge"],
  ]) {
    const attempt = script(json(core({ version: 1 })), answer)
    await assert.rejects(
      persistOnboarding(coreTransport(form, attempt.send), {
        scope,
        draft,
        files: { bank: file },
        intent: "draft",
      }),
      (error) =>
        error instanceof AttachmentRejected &&
        error.kind === "bank" &&
        error.issue === issue
    )
  }
  const other = script(
    json(core({ version: 1 })),
    json({ key: "error.auth.forbidden" }, 403)
  )
  await assert.rejects(
    persistOnboarding(coreTransport(form, other.send), {
      scope,
      draft,
      files: { bank: file },
      intent: "draft",
    }),
    (error) => error instanceof VerificationError && error.status === 403
  )
})

test("a save from a stale editor is reported as a conflict", async () => {
  const form = parseForm(core({ version: 1 }))
  const scope = applicationScope(form, "user-1")
  const draft = {
    kind: "PERSONAL",
    fields: {},
    accessGranted: false,
    attachments: [],
  }
  const attempt = script(json({ key: "error.conflict", params: {} }, 409))
  await assert.rejects(
    persistOnboarding(coreTransport(form, attempt.send), {
      scope,
      draft,
      files: {},
      intent: "draft",
    }),
    StaleApplication
  )
})
