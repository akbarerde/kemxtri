import assert from "node:assert/strict"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { createServer } from "vite"
import {
  initialOnboardingDraft,
  persistOnboarding,
  sameOnboardingScope,
} from "../src/lib/onboarding-application.ts"
import { validateAttachments } from "../src/lib/onboarding.ts"

const scope = {
  userId: "synthetic-owner",
  organizerId: "synthetic-organizer",
  applicationId: "synthetic-application",
  kind: "ORGANIZATION",
}

const snapshot = {
  scope,
  status: "draft",
  maxAttachmentBytes: 1024,
  contact: {
    address: "Jalan Fixture",
    city: "Kota Fixture",
    postalCode: "01234",
    phone: "021 555 ext. 7",
    profileVersion: 0,
    taxId: "SYNTHETIC-LEGACY-TAX",
  },
  verifiedEmail: "owner@example.test",
}

const draft = initialOnboardingDraft(snapshot)
const submission = {
  scope,
  status: "submitted",
  submittedAt: "2026-12-04T13:00:00Z",
  reviewDueAt: "2026-12-10T13:00:00Z",
  maskedTaxId: "****0123",
  maskedAccountNumber: "****4567",
}

test("only an initial draft uses authorized contact prefill", () => {
  assert.deepEqual(draft, {
    kind: "ORGANIZATION",
    profileVersion: 0,
    fields: {
      address: "Jalan Fixture",
      city: "Kota Fixture",
      postalCode: "01234",
      contactPhone: "021 555 ext. 7",
      email: "owner@example.test",
    },
    accessGranted: false,
    attachments: [],
  })
  const reloaded = {
    ...draft,
    fields: { address: "" },
    attachments: ["identity"],
  }
  assert.deepEqual(
    initialOnboardingDraft({ ...snapshot, draft: reloaded }),
    reloaded
  )
})

test("draft writes stay in the requested scope and return acknowledged proof kinds", async () => {
  const files = {
    identity: new File(["fixture"], "identity.pdf", {
      type: "application/pdf",
    }),
  }
  const write = { scope, draft, files, intent: "draft" }
  const response = {
    scope,
    status: "draft",
    documents: [{ id: "synthetic-document", kind: "identity" }],
  }

  const saved = await persistOnboarding(async (request) => {
    assert.deepEqual(request, write)
    return response
  }, write)
  assert.deepEqual(saved, { status: "draft", attachments: ["identity"] })
  await assert.rejects(
    persistOnboarding(async () => submission, write),
    /not confirmed/
  )
  await assert.rejects(
    persistOnboarding(
      async () => ({
        ...response,
        documents: [{ id: "synthetic-document", kind: "unrecognized" }],
      }),
      write
    ),
    /not confirmed/
  )
})

test("both F01-10 document receipts project to proof kinds within their own application", async () => {
  // IDs and PNG bytes from the F01-10 synthetic document fixture.
  const png = Buffer.from(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgaPgPAAIDAYAkYfWXAAAAAElFTkSuQmCC",
    "base64"
  )
  const file = new File([png], "fixture.png", { type: "image/png" })
  const cases = [
    { suffix: "1", kind: "PERSONAL", proof: "identity" },
    { suffix: "2", kind: "ORGANIZATION", proof: "nib" },
  ].map(({ suffix, kind, proof }) => ({
    scope: {
      userId: `10000000-0000-4000-8000-00000000000${suffix}`,
      organizerId: `20000000-0000-4000-8000-00000000000${suffix}`,
      applicationId: `30000000-0000-4000-8000-00000000000${suffix}`,
      kind,
    },
    document: {
      id: `40000000-0000-4000-8000-00000000000${suffix}`,
      kind: proof,
    },
  }))
  for (const current of cases) {
    const active = { ...snapshot, scope: current.scope }
    const draft = initialOnboardingDraft(active)
    const files = { [current.document.kind]: file }
    assert.deepEqual(
      validateAttachments(draft, files, active.maxAttachmentBytes, false),
      {}
    )
    const write = { scope: active.scope, draft, files, intent: "draft" }
    const acknowledgement = (entry) => ({
      scope: entry.scope,
      status: "draft",
      documents: [entry.document],
    })
    const saved = await persistOnboarding(
      async () => acknowledgement(current),
      write
    )
    assert.deepEqual(saved, {
      status: "draft",
      attachments: [current.document.kind],
    })
    const other = cases.find((entry) => entry !== current)
    await assert.rejects(
      persistOnboarding(async () => acknowledgement(other), write),
      /scope changed/
    )
    await assert.rejects(
      persistOnboarding(
        async () => ({
          ...acknowledgement(current),
          documents: [{ kind: current.document.kind }],
        }),
        write
      ),
      /not confirmed/
    )
  }
})

test("a receipt from another user, organizer or application stays outside the view scope", async () => {
  const write = { scope, draft, files: {}, intent: "submit" }
  for (const field of ["userId", "organizerId", "applicationId", "kind"]) {
    const wrongScope = { ...scope, [field]: "PERSONAL" }
    assert.equal(sameOnboardingScope(scope, wrongScope), false)
    await assert.rejects(
      persistOnboarding(
        async () => ({ ...submission, scope: wrongScope }),
        write
      ),
      /scope changed/
    )
  }
  await assert.rejects(
    persistOnboarding(
      async () => assert.fail("wrong draft kind reached the transport"),
      {
        ...write,
        draft: { ...draft, kind: "PERSONAL" },
      }
    ),
    /scope changed/
  )
})

test("submission waits for transport and requires both timestamps and masked values", async () => {
  const write = { scope, draft, files: {}, intent: "submit" }
  const transport = Promise.withResolvers()
  const pending = persistOnboarding(() => transport.promise, write)
  let confirmed = false
  const observed = pending.then(() => {
    confirmed = true
  })
  await Promise.resolve()
  assert.equal(confirmed, false)
  transport.resolve(submission)
  assert.deepEqual(await pending, submission)
  await observed
  assert.equal(confirmed, true)

  for (const response of [
    { scope, status: "draft", documents: [] },
    { ...submission, reviewDueAt: "" },
    { ...submission, reviewDueAt: submission.submittedAt },
    { ...submission, submittedAt: "2026-12-04T13:00:00" },
    { ...submission, maskedTaxId: "00000000000123" },
    { ...submission, maskedTaxId: "****00123" },
    { ...submission, maskedAccountNumber: "" },
  ]) {
    await assert.rejects(
      persistOnboarding(async () => response, write),
      /not confirmed/
    )
  }
  await assert.rejects(
    persistOnboarding(async () => {
      throw new Error("offline")
    }, write),
    /offline/
  )
})

test("TanStack view renders only the matched draft or masked Core receipt", async (t) => {
  const server = await createServer({
    root: fileURLToPath(new URL("../", import.meta.url)),
    configFile: false,
    resolve: { tsconfigPaths: true },
    optimizeDeps: { noDiscovery: true, include: [] },
    server: { middlewareMode: true, watch: null, ws: false },
  })
  t.after(() => server.close())
  const { renderOnboarding } = await server.ssrLoadModule(
    "/tests/fixtures/render-onboarding.tsx"
  )

  const form = await renderOnboarding(scope, snapshot)
  assert.match(form, /Pengajuan Organization/)
  assert.match(form, /Nomor telepon perusahaan/)
  assert.match(form, /Jalan Fixture/)
  assert.match(form, /Tujuan penggunaan dan akses data/)
  assert.doesNotMatch(form, /SYNTHETIC-LEGACY-TAX|Pengajuan dikirim/)

  const receipt = await renderOnboarding(scope, submission)
  assert.match(receipt, /Pengajuan dikirim/)
  assert.match(receipt, /Tenggat peninjauan/)
  assert.match(receipt, /20\.00 WIB/)
  assert.match(receipt, /\*{4}0123/)
  assert.match(receipt, /\*{4}4567/)
  assert.doesNotMatch(receipt, /<form|Jalan Fixture/)

  const waiting = await renderOnboarding(scope, {
    ...submission,
    applicationStatus: "under_review",
  })
  assert.match(waiting, /Status: Dalam peninjauan/)
  assert.match(waiting, /\*{4}4567/)
  assert.doesNotMatch(waiting, /<form/)

  const foreign = await renderOnboarding(
    { ...scope, userId: "another-owner" },
    snapshot
  )
  assert.match(foreign, /Pengajuan ini belum dapat dibuka/)
  assert.doesNotMatch(foreign, /<form|Jalan Fixture/)

  const unmasked = await renderOnboarding(scope, {
    ...submission,
    maskedAccountNumber: "0000004567",
  })
  assert.match(unmasked, /Pengajuan ini belum dapat dibuka/)
  assert.doesNotMatch(unmasked, /Pengajuan dikirim|0000004567/)
})
