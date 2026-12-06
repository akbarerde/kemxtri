const assert = require("node:assert/strict")
const { spawn } = require("node:child_process")
const { createHash } = require("node:crypto")
const { once } = require("node:events")
const {
  mkdir,
  mkdtemp,
  readFile,
  realpath,
  rm,
  writeFile,
} = require("node:fs/promises")
const { createServer: createHttpServer, request } = require("node:http")
const { createServer } = require("node:net")
const { tmpdir } = require("node:os")
const { basename, dirname, join, resolve } = require("node:path")
const { setTimeout: delay } = require("node:timers/promises")

let step = "validate fixture"
async function main() {
  const [binary, library, origin] = process.argv.slice(2)
  assert.ok(
    binary && library && origin,
    "Pass a Console or Studio executable, Playwright Core and Organizer origin"
  )
  assert.match(origin, /^http:\/\/127\.0\.0\.1:[1-9][0-9]{0,4}$/)
  const marker = await fetch(`${origin}/`, {
    redirect: "error",
    signal: AbortSignal.timeout(5_000),
  })
  assert.equal(marker.headers.get("x-kemxtri-fixture"), "f01-06")
  await marker.body?.cancel()
  const { chromium } = require(resolve(library))
  const version = require(join(resolve(library), "package.json")).version
  const executable = await realpath(binary)
  const appId = /^kemxtri-(console|studio)\.exe$/i
    .exec(basename(executable))?.[1]
    .toLowerCase()
  assert.ok(
    appId,
    "The executable must be named kemxtri-console.exe or kemxtri-studio.exe"
  )
  const otherApp = appId === "console" ? "studio" : "console"
  const sha = createHash("sha256")
    .update(await readFile(executable))
    .digest("hex")
  const tempRoot = await realpath(tmpdir())
  const scratch = await mkdtemp(join(tempRoot, "kemxtri-f0106-cdp-"))
  assert.equal(dirname(scratch), tempRoot)

  let app, browser, page, proxy, token
  const api = (path, body) =>
    fetch(origin + path, {
      method: "POST",
      headers: {
        authorization: `Bearer ${token}`,
        "content-type": "application/json",
      },
      body: JSON.stringify(body),
      redirect: "error",
      signal: AbortSignal.timeout(5_000),
    })
  const invoke = (command, args = {}) =>
    page.evaluate(
      ({ command, args }) => window.__TAURI_INTERNALS__.invoke(command, args),
      { command, args }
    )
  try {
    step = `launch isolated ${appId} and connect WebView2`
    const profile = join(scratch, appId)
    await mkdir(profile)
    const settings = join(profile, "settings.json")
    await writeFile(settings, JSON.stringify({ serverUrl: origin }))
    const listener = createServer().listen(0, "127.0.0.1")
    await once(listener, "listening")
    const { port } = listener.address()
    await new Promise((finish) => listener.close(finish))
    const endpoint = `http://127.0.0.1:${port}`
    app = spawn(executable, [], {
      windowsHide: true,
      stdio: "ignore",
      env: {
        ...process.env,
        KEMXTRI_DATA_DIR: profile,
        WEBVIEW2_USER_DATA_FOLDER: join(profile, "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-address=127.0.0.1 --remote-debugging-port=${port}`,
      },
    })
    let launchError
    app.on("error", (error) => {
      launchError = error
    })
    const deadline = Date.now() + 30_000
    while (Date.now() < deadline && !browser) {
      if (launchError) throw launchError
      if (app.exitCode !== null)
        throw new Error(`${appId} exited with code ${app.exitCode}`)
      try {
        browser = await chromium.connectOverCDP(endpoint, { timeout: 1_500 })
      } catch {
        await delay(250)
      }
    }
    assert.ok(browser, "WebView2 CDP endpoint did not become ready")
    const context = browser.contexts()[0]
    page =
      context.pages()[0] ??
      (await context.waitForEvent("page", { timeout: 15_000 }))
    page.setDefaultTimeout(25_000)
    await page.waitForFunction(() => Boolean(window.__TAURI_INTERNALS__))
    console.log(
      `PASS: WebView2 attached via loopback, Playwright Core ${version}; ${appId} SHA-256 ${sha}`
    )

    step = `browser login through ${appId} UI`
    const signIn = page.getByRole("button", { name: /^(Masuk|Sign in)$/i })
    const menu = page.getByRole("button", {
      name: /^(Menu akun|Account menu)$/i,
    })
    await page
      .getByText(
        /lanjutkan di browser bawaan|continue in your default browser/i
      )
      .waitFor()
    assert.ok(
      (await invoke("session_get", { serverUrl: origin })) === null,
      "fresh profile already has a credential"
    )
    await signIn.click()
    await menu.waitFor()
    console.log(
      `PASS: ${appId} signed in through native IPC and system browser PKCE`
    )

    step = "credential scope and reload"
    token = await invoke("session_get", { serverUrl: origin })
    assert.ok(
      typeof token === "string" && /^[a-zA-Z0-9_-]{43}$/.test(token),
      "Windows app did not save a Core bearer"
    )
    const otherOrigin = "http://127.0.0.1:1"
    assert.ok(
      (await invoke("session_get", { serverUrl: otherOrigin })) === null,
      "other server resolved the credential"
    )
    const previousSettings = await readFile(settings)
    await writeFile(settings, JSON.stringify({ serverUrl: otherOrigin }))
    try {
      assert.ok(
        (await invoke("session_get", { serverUrl: otherOrigin })) === null,
        "changing the configured server made the saved credential available"
      )
    } finally {
      await writeFile(settings, previousSettings)
    }
    const actor = await api("/api/v1/rpc/whoami", {})
    assert.equal(actor.status, 200)
    const user = await actor.json()
    assert.equal(user.name, "Synthetic Staff")
    assert.equal(user.role, "owner")
    assert.equal((await api("/api/auth/activity", { app: appId })).status, 204)
    assert.equal(
      (await api("/api/auth/activity", { app: otherApp })).status,
      401
    )
    assert.equal(
      (await api("/api/v1/rpc/list_users", {})).status,
      appId === "console" ? 200 : 403
    )
    await page.reload()
    await menu.waitFor()
    assert.ok(
      (await invoke("session_get", { serverUrl: origin })) === token,
      "reload lost the saved credential"
    )
    console.log(
      `PASS: ${appId} credential survives reload, is bound to Core origin and enforces app scope against ${otherApp}`
    )

    step = "UI logout and revocation"
    await menu.click()
    await page.getByRole("menuitem", { name: /^(Keluar|Sign out)$/i }).click()
    await signIn.waitFor()
    assert.equal((await api("/api/v1/rpc/whoami", {})).status, 401)
    assert.ok(
      (await invoke("session_get", { serverUrl: origin })) === null,
      "logout left a credential in Windows"
    )
    token = null
    console.log(
      "PASS: UI logout cleared Windows credentials and revoked the Core bearer"
    )

    step = "unreadable sign-in options at start"
    // A saved credential the server rejects, while the first options read fails.
    const core = new URL(origin)
    let optionsReads = 0
    let passwordSignIns = 0
    proxy = createHttpServer((incoming, reply) => {
      if (incoming.url === "/api/auth/sign-in/email") passwordSignIns++
      if (incoming.url === "/api/auth/options" && ++optionsReads === 1) {
        return reply.writeHead(503).end()
      }
      const upstream = request(
        {
          host: core.hostname,
          port: core.port,
          method: incoming.method,
          path: incoming.url,
          headers: { ...incoming.headers, host: core.host },
        },
        (answer) => {
          reply.writeHead(answer.statusCode, answer.headers)
          answer.pipe(reply)
        }
      )
      upstream.on("error", () => reply.destroy())
      incoming.pipe(upstream)
    }).listen(0, "127.0.0.1")
    await once(proxy, "listening")
    const proxied = `http://127.0.0.1:${proxy.address().port}`
    await writeFile(settings, JSON.stringify({ serverUrl: proxied }))
    await invoke("session_set", { token: "x".repeat(43), serverUrl: proxied })
    await page.reload()
    await page
      .getByText(
        /lanjutkan di browser bawaan|continue in your default browser/i
      )
      .waitFor()
    assert.equal(await page.locator("#session-password").count(), 0)
    assert.ok(
      (await invoke("session_get", { serverUrl: proxied })) === null,
      "rejected credential stayed in Windows"
    )
    assert.ok(optionsReads >= 2, "sign-in options were not read again")
    assert.equal(passwordSignIns, 0)
    console.log(
      "PASS: sign-in mode is read again after a failed options request"
    )
  } finally {
    if (token) await api("/api/auth/sign-out", {}).catch(() => undefined)
    if (page) await invoke("session_clear").catch(() => undefined)
    if (browser) await browser.close().catch(() => undefined)
    proxy?.closeAllConnections()
    proxy?.close()
    if (app?.pid && app.exitCode === null && app.signalCode === null) {
      const closed = once(app, "exit")
      app.kill()
      await closed
    }
    await rm(scratch, {
      recursive: true,
      force: true,
      maxRetries: 8,
      retryDelay: 200,
    })
  }
}

main().catch((error) => {
  console.error(`FAIL at ${step}: ${error.message}`)
  process.exitCode = 1
})
