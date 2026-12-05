const assert = require("node:assert/strict")
const { spawn } = require("node:child_process")
const { randomBytes } = require("node:crypto")
const { once } = require("node:events")
const { readFile, realpath } = require("node:fs/promises")
const { createServer } = require("node:net")
const { dirname, join, resolve } = require("node:path")
const { setTimeout: delay } = require("node:timers/promises")

async function main() {
  const [binary, library] = process.argv.slice(2)
  assert.ok(
    binary && library && process.env.F01_04_SESSION_FILE,
    "Pass the Console binary, Playwright Core directory, and synthetic session file"
  )
  const { chromium } = require(resolve(library))
  const sessionFile = await realpath(process.env.F01_04_SESSION_FILE)
  const { origin, profile } = JSON.parse(await readFile(sessionFile, "utf8"))
  assert.match(origin, /^http:\/\/127\.0\.0\.1:\d+$/)
  assert.equal(await realpath(profile), join(dirname(sessionFile), "console"))

  const listener = createServer().listen(0, "127.0.0.1")
  await once(listener, "listening")
  const { port } = listener.address()
  await new Promise((finish) => listener.close(finish))
  const endpoint = `http://127.0.0.1:${port}`
  const app = spawn(resolve(binary), [], {
    windowsHide: true,
    stdio: "ignore",
    env: {
      ...process.env,
      KEMXTRI_DATA_DIR: profile,
      WEBVIEW2_USER_DATA_FOLDER: join(profile, "webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-address=127.0.0.1 --remote-debugging-port=${port}`,
    },
  })
  let browser
  try {
    const deadline = Date.now() + 30_000
    while (Date.now() < deadline && !browser) {
      if (app.exitCode !== null)
        throw new Error(`Console exited with code ${app.exitCode}`)
      try {
        browser = await chromium.connectOverCDP(endpoint, { timeout: 1500 })
      } catch {
        await delay(300)
      }
    }
    assert.ok(browser, "Console WebView2 CDP endpoint did not become ready")
    const context = browser.contexts()[0]
    const page =
      context.pages()[0] ??
      (await context.waitForEvent("page", { timeout: 15_000 }))
    page.setDefaultTimeout(20_000)
    await page.waitForFunction(() => Boolean(window.__TAURI_INTERNALS__))
    await page.getByRole("button", { name: /^(Inventaris|Inventory)$/i }).click()
    await page.getByRole("link", { name: /^(Barang|Items)$/i }).click()
    await page
      .getByRole("button", { name: /^(Tambah Barang|Add Item)$/i })
      .click()
    const dialog = page.getByRole("dialog")
    const suffix = randomBytes(3).toString("hex").toUpperCase()
    const name = `F01-04 Windows ${suffix}`
    await dialog.locator("#inventory-item-code").fill(`F0104-W-${suffix}`)
    await dialog.locator("#inventory-item-name").fill(name)
    await dialog.locator("#inventory-item-category").click()
    await page.getByRole("option", { name: "Material", exact: true }).click()
    const minimum = dialog.locator("#inventory-item-min-stock")
    const submit = dialog.getByRole("button", {
      name: /^(Tambah Barang|Add Item)$/i,
    })
    const lang = await page.locator("html").getAttribute("lang")
    await minimum.fill(lang === "id" ? "1,5" : "1.5")
    await submit.click()
    await dialog
      .getByText(/(referensi permintaan|request reference) [0-9a-f-]{36}/i)
      .waitFor()
    assert.equal(await minimum.getAttribute("aria-invalid"), "true")
    await dialog.getByText(/(bilangan bulat|whole number)/i).waitFor()

    await minimum.fill("0")
    await submit.press("Enter")
    await dialog.waitFor({ state: "hidden" })
    await page.getByText(name, { exact: true }).waitFor()
    console.log(
      "Windows Console rendered whole-unit validation and created the item with minStock 0."
    )
  } finally {
    if (browser) await browser.close()
    if (app.pid && app.exitCode === null && app.signalCode === null) {
      const closed = once(app, "exit")
      app.kill()
      await closed
    }
  }
}

main().catch((error) => {
  console.error(error.message)
  process.exitCode = 1
})
