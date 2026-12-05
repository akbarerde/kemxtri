import { request } from "node:http"
import { access, readFile, realpath } from "node:fs/promises"
import { extname, isAbsolute, relative, resolve } from "node:path"
import { createInterface } from "node:readline"
import { fileURLToPath } from "node:url"

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".woff2": "font/woff2",
}

const tracedPaths = new Set([
  "/api/v1/rpc/app_info",
  "/api/auth/options",
  "/api/auth/oidc/native/start",
  "/api/auth/oidc/native/exchange",
  "/api/auth/sign-out",
])

async function readBuiltAsset(root, address) {
  try {
    const { pathname } = new URL(address, "http://fixture.localhost")
    if (!/^\/[a-zA-Z0-9_./-]*$/.test(pathname)) return null
    const extension = extname(pathname)
    const type = types[extension || ".html"]
    if (!type) return null
    const file = extension ? `.${pathname}` : "./index.html"
    const asset = await realpath(resolve(root, file))
    const insideRoot = relative(root, asset)
    if (isAbsolute(insideRoot) || insideRoot.startsWith("..")) return null
    return { type, bytes: await readFile(asset) }
  } catch {
    return null
  }
}

function page(app, origins) {
  return `<!doctype html>
<html lang="en"><meta charset="utf-8">
<title>Synthetic F01-06 · ${app}</title>
<h1>Synthetic F01-06 · ${app}</h1>
<nav aria-label="Fixture apps">${Object.entries(origins)
    .map(([name, url]) => `<a href="${url}/">${name}</a>`)
    .join(" ")}</nav>
<p><a href="/api/auth/oidc/start">Sign in</a> <button type="button">Sign out</button></p>
<p role="status">Checking session</p>
<script>
  const status = document.querySelector('[role=status]')
  async function refresh() {
    try {
      const response = await fetch("/api/auth/get-session")
      if (!response.ok) throw Error()
      const result = await response.json()
      status.textContent = result?.user ? "Signed in as " + result.user.name : "Signed out"
    } catch {
      status.textContent = "Session check failed"
    }
  }
  document.querySelector('button').onclick = async () => {
    try {
      const response = await fetch("/api/auth/sign-out", { method: "POST" })
      if (!response.ok) throw Error()
      const result = await response.json()
      if (result.logoutUrl) window.location.assign(result.logoutUrl)
      else await refresh()
    } catch {
      status.textContent = "Sign out failed"
    }
  }
  window.addEventListener("pageshow", refresh)
</script>
</html>`
}

export async function serveBrowserFixture({
  edge,
  port,
  hosts,
  origin,
  scratch,
  builtApps,
}) {
  const roots = new Map()
  if (builtApps) {
    for (const app of Object.keys(hosts)) {
      const path = fileURLToPath(
        new URL(`../../apps/web/${app}/dist/client/`, import.meta.url)
      )
      const root = await realpath(path)
      await access(resolve(root, "index.html"))
      roots.set(app, root)
    }
  }
  const origins = Object.fromEntries(
    Object.entries(hosts).map(([app, host]) => [app, origin(host)])
  )
  const entries = new Map(
    Object.entries(origins).map(([app, url]) => [new URL(url).host, app])
  )
  edge.on("request", async (req, res) => {
    const app = entries.get(req.headers.host)
    if (!app || !req.url.startsWith("/")) {
      res.writeHead(421).end()
      return
    }
    if (req.url.startsWith("/api/")) {
      const upstream = request(
        {
          hostname: "127.0.0.1",
          port,
          path: req.url,
          method: req.method,
          headers: req.headers,
          signal: AbortSignal.timeout(15_000),
        },
        (response) => {
          const path = req.url.split("?", 1)[0]
          if (tracedPaths.has(path)) {
            console.log(
              `FIXTURE ${app} ${req.method} ${path} ${response.statusCode}`
            )
          }
          res.writeHead(response.statusCode, response.rawHeaders)
          response.pipe(res)
        }
      )
      upstream.on("error", () => {
        if (!res.headersSent) res.writeHead(502)
        res.end()
      })
      req.pipe(upstream)
      return
    }
    if (req.method !== "GET") {
      res.writeHead(405).end()
      return
    }
    const asset = builtApps
      ? await readBuiltAsset(roots.get(app), req.url)
      : { type: "text/html; charset=utf-8", bytes: page(app, origins) }
    if (!asset) {
      res.writeHead(404).end()
      return
    }
    res
      .writeHead(200, {
        "content-type": asset.type,
        "cache-control": "no-store",
        "referrer-policy": "no-referrer",
        "x-kemxtri-fixture": "f01-06",
      })
      .end(asset.bytes)
  })
  console.log("READY: isolated F01-06 browser and native fixture")
  for (const [app, url] of Object.entries(origins))
    console.log(`${app} ${url}/`)
  console.log(`scratch ${scratch}`)
  const signals = ["SIGINT", "SIGTERM"]
  const input = createInterface({ input: process.stdin, terminal: false })
  let finish
  try {
    await new Promise((done) => {
      finish = done
      signals.forEach((signal) => process.once(signal, done))
      input.on("line", (line) => {
        if (line.trim() === "stop") done()
      })
    })
  } finally {
    input.close()
    signals.forEach((signal) => process.off(signal, finish))
  }
}
