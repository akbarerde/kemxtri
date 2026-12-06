const assert = require("node:assert/strict")
const path = require("node:path")

const [origin = "http://127.0.0.1:43023", toolsDir] = process.argv.slice(2)
if (!toolsDir)
  throw new Error("Pass the directory containing playwright-core and axe-core")
const { chromium } = require(path.resolve(toolsDir, "playwright-core"))
const axe = path.resolve(toolsDir, "axe-core", "axe.min.js")

async function audit(page) {
  await page.addScriptTag({ path: axe })
  const violations = await page.evaluate(
    async () => (await window.axe.run()).violations
  )
  assert.deepEqual(
    violations.map(({ id, nodes }) => ({
      id,
      nodes: nodes.map(({ target }) => target),
    })),
    []
  )
}

async function run() {
  const browser = await chromium.launch({ channel: "msedge" })
  try {
    const context = await browser.newContext({
      viewport: { width: 960, height: 720 },
      timezoneId: "America/Los_Angeles",
    })
    const blocked = []
    await context.route("**/*", async (route) => {
      const request = route.request()
      const url = new URL(request.url())
      if (
        url.origin !== origin ||
        request.method() !== "GET" ||
        url.pathname.startsWith("/api/")
      ) {
        blocked.push(`${request.method()} ${url.origin}${url.pathname}`)
        await route.abort()
        return
      }
      await route.continue()
    })

    const page = await context.newPage()
    const failure = []
    page.on("pageerror", (error) => failure.push(error.message))
    await page.goto(`${origin}/tests/verification-queue.html`)
    const table = page.getByRole("table", { name: "Verification queue" })
    const calendar = page.getByRole("combobox", { name: "Test calendar" })
    const checkpoint = page.getByRole("combobox", { name: "Queue checkpoint" })
    const liveStatus = page.getByRole("status")
    await table.getByText("Under review", { exact: true }).waitFor()
    const fallback = table.getByText("No reason recorded", { exact: true })
    assert.equal(
      await fallback.evaluate((el) => el.closest("[lang]").lang),
      "en"
    )
    assert.match(await liveStatus.textContent(), /2 review rounds, 0 overdue/)
    await audit(page)

    await page.keyboard.press("Tab")
    assert.equal(
      await calendar.evaluate(
        (el) => el === document.activeElement && el.matches(":focus-visible")
      ),
      true
    )
    await page.keyboard.press("Tab")
    assert.equal(
      await checkpoint.evaluate(
        (el) => el === document.activeElement && el.matches(":focus-visible")
      ),
      true
    )
    await page.keyboard.press("ArrowDown")
    await table.getByText("Overdue", { exact: true }).waitFor()
    assert.match(await liveStatus.textContent(), /2 review rounds, 1 overdue/)
    assert.equal(
      await checkpoint.evaluate((el) => el === document.activeElement),
      true
    )
    await page.keyboard.press("Tab")
    const region = page.getByRole("region", { name: "Verification queue" })
    assert.equal(
      await region.evaluate((el) => el === document.activeElement),
      true
    )

    for (const [calendarId, day] of [
      ["no-holidays", "15"],
      ["collective-leave", "16"],
      ["national-holiday", "16"],
    ]) {
      await calendar.selectOption(calendarId)
      for (const checkpointId of [
        "a-submit-2",
        "a-submit-initial-after-hours",
      ]) {
        await checkpoint.selectOption(checkpointId)
        const due = table.locator(
          `time[datetime="2026-07-${day}T20:00:00+07:00"]`
        )
        assert.match(
          await due.textContent(),
          new RegExp(`${day} Jul 2026, 20:00 WIB`)
        )
        const received = table.locator(
          'time[datetime="2026-07-10T20:00:00+07:00"]'
        )
        assert.match(await received.textContent(), /10 Jul 2026, 20:00 WIB/)
        assert.equal(
          await table.getByText("Submitted", { exact: true }).count(),
          1
        )
      }
    }

    await checkpoint.selectOption("a-approve-2-retry")
    for (const text of ["Approved", "Revision required", "Rejected"]) {
      assert.equal(await table.getByText(text, { exact: true }).count(), 1)
    }
    const revisionReason = table.getByText(
      "Bukti rekening sintetis perlu diperbarui.",
      {
        exact: true,
      }
    )
    assert.equal(await revisionReason.getAttribute("lang"), "id")
    assert.doesNotMatch(
      await page.locator("main").innerText(),
      /@example\.test|doc-[ab]-/
    )
    await page.setViewportSize({ width: 360, height: 720 })
    assert.equal(
      await page.evaluate(
        () => document.documentElement.scrollWidth === innerWidth
      ),
      true
    )
    assert.equal(
      await region.evaluate((el) => el.scrollWidth > el.clientWidth),
      true
    )
    await region.focus()
    await page.keyboard.press("ArrowRight")
    await page.waitForFunction(() => document.activeElement.scrollLeft > 0)
    await page.emulateMedia({ colorScheme: "dark" })
    await page.reload()
    await table.waitFor()
    assert.equal(
      await page
        .locator("html")
        .evaluate((el) => el.classList.contains("dark")),
      true
    )
    await audit(page)
    assert.deepEqual(failure, [])
    assert.deepEqual(blocked, [])
    console.log(
      `Edge ${browser.version()}: keyboard, WCAG scan, WIB deadlines, round history and local read-only traffic passed`
    )
  } finally {
    await browser.close()
  }
}

run().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
