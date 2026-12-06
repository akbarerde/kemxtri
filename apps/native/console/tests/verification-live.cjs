// Drives the live verification page in Edge against requests the script answers itself,
// in the shape Core sends. It checks what the page sends and shows, not Core.
const assert = require("node:assert/strict")
const path = require("node:path")

const [origin = "http://127.0.0.1:43023", toolsDir] = process.argv.slice(2)
if (!toolsDir)
  throw new Error("Pass the directory containing playwright-core and axe-core")
const { chromium } = require(path.resolve(toolsDir, "playwright-core"))
const axe = path.resolve(toolsDir, "axe-core", "axe.min.js")
const API = "/api/v1/organizer-verification"
const APP = "11111111-1111-4111-8111-111111111111"

const round = (over) => ({
  applicationId: APP,
  organizerId: "22222222-2222-4222-8222-222222222222",
  kind: "personal",
  applicant: "Fixture Person",
  round: 1,
  state: "awaiting_assignment",
  applicationStatus: "submitted",
  submittedAt: "2026-07-03T20:00:00+07:00",
  submittedAtMs: 1783083600000,
  reviewDueAt: "2026-07-08T20:00:00+07:00",
  reviewDueAtMs: 1783515600000,
  overdue: false,
  alertRaisedAt: null,
  reviewer: null,
  assignedToMe: false,
  outcome: null,
  reason: null,
  decidedAt: null,
  maskedTaxId: "****0123",
  maskedAccountNumber: "****4567",
  receivedInService: false,
  proofs: [],
  ...over,
})

async function audit(page) {
  await page.addScriptTag({ path: axe })
  const violations = await page.evaluate(
    async () => (await window.axe.run()).violations
  )
  assert.deepEqual(
    violations.map(({ id, nodes }) => ({
      id,
      target: nodes.map((n) => n.target),
    })),
    []
  )
}

async function open(browser, answer) {
  const context = await browser.newContext({
    viewport: { width: 1100, height: 760 },
    timezoneId: "America/Los_Angeles",
  })
  const seen = []
  const blocked = []
  await context.route("**/*", async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    if (url.origin !== origin) {
      blocked.push(`${request.method()} ${url.origin}${url.pathname}`)
      return route.abort()
    }
    if (url.pathname.startsWith(API)) {
      const body = request.postData()
      seen.push({
        method: request.method(),
        path: url.pathname.slice(API.length),
        auth: request.headers().authorization,
        body: body ? JSON.parse(body) : undefined,
      })
      const reply = answer(request.method(), url.pathname.slice(API.length))
      return route.fulfill({
        status: reply.status ?? 200,
        contentType: "application/json",
        body: JSON.stringify(reply.body ?? {}),
      })
    }
    if (request.method() !== "GET") {
      blocked.push(`${request.method()} ${url.pathname}`)
      return route.abort()
    }
    return route.continue()
  })
  const page = await context.newPage()
  const errors = []
  page.on("pageerror", (error) => errors.push(error.message))
  return { page, seen, blocked, errors, context }
}

async function run() {
  const browser = await chromium.launch({ channel: "msedge" })
  try {
    // A lead: sees every round, the reviewers, and assigns one.
    let state = round({})
    const lead = await open(browser, (method, p) => {
      if (p === "/queue")
        return {
          body: { asOf: 1783139400000, serviceOpen: false, rounds: [state] },
        }
      if (p === "/reviewers")
        return {
          body: { reviewers: [{ id: "rev-1", name: "Fixture Reviewer" }] },
        }
      if (method === "PUT") {
        state = round({
          state: "in_review",
          reviewer: "Fixture Reviewer",
          applicationStatus: "under_review",
        })
        return { body: state }
      }
      return { status: 404 }
    })
    await lead.page.goto(`${origin}/tests/verification-live.html`)
    const table = lead.page.getByRole("table", { name: "Verification queue" })
    await table.getByText("Fixture Person").waitFor()
    // Friday 20:00 WIB shows as WIB although the browser is in Los Angeles, with the
    // after-hours note, and the deadline keeps the hour.
    assert.match(
      await table
        .locator('time[datetime="2026-07-03T20:00:00+07:00"]')
        .textContent(),
      /3 Jul 2026, 20:00 WIB/
    )
    assert.match(
      await table
        .locator('time[datetime="2026-07-08T20:00:00+07:00"]')
        .textContent(),
      /8 Jul 2026, 20:00 WIB/
    )
    await table.getByText("Received outside service hours").waitFor()
    await table.getByText("Not assigned").waitFor()
    assert.match(
      await lead.page.getByRole("status").first().textContent(),
      /1 review round, 0 overdue/
    )
    await audit(lead.page)

    // Keyboard: choose the reviewer with the select, then press the button.
    const choose = lead.page.getByRole("combobox", {
      name: "Reviewer for round 1",
    })
    const assign = lead.page.getByRole("button", {
      name: "Assign",
      exact: true,
    })
    assert.equal(await assign.isDisabled(), true)
    await choose.focus()
    await lead.page.keyboard.press("ArrowDown")
    assert.equal(await assign.isDisabled(), false)
    await assign.focus()
    await lead.page.keyboard.press("Enter")
    await table.getByText("Fixture Reviewer", { exact: true }).first().waitFor()
    const put = lead.seen.find((r) => r.method === "PUT")
    assert.deepEqual(put, {
      method: "PUT",
      path: `/applications/${APP}/rounds/1/reviewer`,
      auth: "Bearer synthetic-session",
      body: { reviewer: "rev-1" },
    })
    // A lead who does not review has no Review button.
    assert.equal(
      await lead.page
        .getByRole("button", { name: "Review", exact: true })
        .count(),
      0
    )
    assert.deepEqual(lead.errors, [])
    assert.deepEqual(lead.blocked, [])
    await lead.context.close()

    // The assigned reviewer: opens the round, reads the proofs, decides with a reason.
    const mine = round({
      state: "in_review",
      applicationStatus: "under_review",
      reviewer: "Fixture Reviewer",
      assignedToMe: true,
      proofs: [
        {
          id: "33333333-3333-4333-8333-333333333333",
          kind: "bank",
          mediaType: "image/png",
          sizeBytes: 70,
        },
      ],
    })
    const reviewer = await open(browser, (method, p) => {
      if (p === "/queue")
        return { body: { asOf: 1783139400000, rounds: [mine] } }
      if (p === "/reviewers") return { status: 403 }
      if (p.endsWith("/decision")) return { status: 201, body: {} }
      return { status: 404 }
    })
    await reviewer.page.goto(`${origin}/tests/verification-live.html`)
    const review = reviewer.page.getByRole("button", {
      name: "Review",
      exact: true,
    })
    await review.waitFor()
    assert.equal(
      await reviewer.page
        .getByRole("button", { name: "Assign", exact: true })
        .count(),
      0
    )
    await review.focus()
    await reviewer.page.keyboard.press("Enter")
    const dialog = reviewer.page.getByRole("dialog", { name: "Review round 1" })
    await dialog.waitFor()
    await dialog.getByRole("button", { name: "Download bank proof" }).waitFor()
    await audit(reviewer.page)
    const save = dialog.getByRole("button", { name: "Save decision" })
    assert.equal(await save.isDisabled(), true, "a decision needs a reason")
    const reasonBox = dialog.getByRole("textbox", {
      name: "Reason shown to the applicant",
    })
    await reasonBox.fill("Bukti rekening perlu diperbarui.")
    assert.equal(
      await save.isDisabled(),
      true,
      "a reason alone must not choose the decision"
    )
    await dialog
      .getByRole("combobox", { name: "Decision" })
      .selectOption("revision_required")
    assert.equal(await save.isDisabled(), false)
    await save.click()
    await reviewer.page.getByText("Decision saved.").waitFor()
    const post = reviewer.seen.find((r) => r.method === "POST")
    assert.deepEqual(post, {
      method: "POST",
      path: `/applications/${APP}/rounds/1/decision`,
      auth: "Bearer synthetic-session",
      body: {
        outcome: "revision_required",
        reason: "Bukti rekening perlu diperbarui.",
      },
    })
    assert.deepEqual(reviewer.errors, [])
    assert.deepEqual(reviewer.blocked, [])
    await reviewer.context.close()

    // A decided round is not editable, and an overdue round says so.
    const done = await open(browser, (method, p) => {
      if (p === "/queue")
        return {
          body: {
            asOf: 1783600000000,
            rounds: [
              round({
                state: "decided",
                applicationStatus: "submitted",
                reviewer: "Fixture Reviewer",
                assignedToMe: true,
                outcome: "revision_required",
                reason: "Upload a sharper bank proof.",
              }),
              round({
                round: 2,
                state: "in_review",
                applicationStatus: "under_review",
                overdue: true,
                alertRaisedAt: "2026-07-09T09:00:00+07:00",
              }),
              round({
                round: 3,
                state: "decided",
                applicationStatus: "approved",
                reviewer: "Fixture Reviewer",
                outcome: "approved",
                reason: "Proofs match.",
                receivedInService: true,
              }),
            ],
          },
        }
      return { status: 403 }
    })
    await done.page.goto(`${origin}/tests/verification-live.html`)
    const rows = done.page.getByRole("table", { name: "Verification queue" })
    await rows.getByText("Overdue", { exact: true }).waitFor()
    assert.match(
      await done.page.getByRole("status").first().textContent(),
      /3 review rounds, 1 overdue/
    )
    await rows.getByText("Proofs match.").waitFor()
    // Round 1 keeps its own outcome and reason although the application is open again,
    // and its owner is not offered Review for it.
    const first = rows.getByRole("row").filter({ hasText: "Upload a sharper" })
    await first.getByText("Revision required").waitFor()
    assert.equal(await first.getByText("Submitted", { exact: true }).count(), 0)
    assert.equal(
      await done.page.getByRole("button", { name: /Assign|Review/ }).count(),
      0
    )
    await done.context.close()

    // A staff account with no role is told so and sees no queue.
    const denied = await open(browser, () => ({ status: 403 }))
    await denied.page.goto(`${origin}/tests/verification-live.html`)
    await denied.page
      .getByRole("alert")
      .getByText(/no verification role/)
      .waitFor()
    assert.equal(await denied.page.getByRole("table").count(), 0)
    await denied.context.close()

    console.log(
      `Edge ${browser.version()}: live queue assign, review, decision payloads, WIB display, WCAG scan and refusal states passed`
    )
  } finally {
    await browser.close()
  }
}

run().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
