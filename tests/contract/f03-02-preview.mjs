// Loopback fixture upstream for the Organizer Vite proxy. Send synthetic files only.
import { spawn } from "node:child_process"
import { createServer } from "node:http"
import { isAbsolute } from "node:path"

const renderer = process.argv[2]
const port = Number(process.argv[3] ?? 3082)
if (!renderer || !isAbsolute(renderer) || !Number.isInteger(port)) {
  throw new Error(
    "Usage: node tests/contract/f03-02-preview.mjs <absolute renderer path> [port]"
  )
}

const maxArtworkBytes = 5 * 1024 * 1024
const maxRequestBytes = maxArtworkBytes + 32 * 1024
const errors = new Set([
  "capacity",
  "prefix",
  "numberZone",
  "qrZone",
  "artwork",
  "invalid",
])

function render(args, input) {
  return new Promise((resolve, reject) => {
    const child = spawn(renderer, args, { windowsHide: true, timeout: 15_000 })
    const stdout = []
    const stderr = []
    child.stdout.on("data", (chunk) => stdout.push(chunk))
    child.stderr.on("data", (chunk) => stderr.push(chunk))
    child.stdin.on("error", reject)
    child.on("error", reject)
    child.on("close", (status) => {
      if (status === 0) resolve(Buffer.concat(stdout))
      else reject(new Error(Buffer.concat(stderr).toString().trim()))
    })
    child.stdin.end(input)
  })
}

function send(response, status, body, type = "application/json") {
  response.writeHead(status, {
    "Content-Type": type,
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
  })
  response.end(body)
}

function problem(response, status, code) {
  send(response, status, JSON.stringify({ code }))
}

const path = "/api/fixtures/f03-02/preview"
const server = createServer(async (request, response) => {
  const host = request.headers.host ?? ""
  if (!/^(localhost|127\.0\.0\.1)(:\d+)?$/.test(host) || request.url !== path) {
    return problem(response, 404, "unavailable")
  }
  if (request.method === "GET") {
    try {
      return send(response, 200, await render(["--defaults"]))
    } catch {
      return problem(response, 503, "unavailable")
    }
  }
  if (
    request.method !== "POST" ||
    request.headers.origin !== `http://${host}`
  ) {
    return problem(response, 403, "unavailable")
  }
  const length = Number(request.headers["content-length"])
  if (!Number.isSafeInteger(length) || length < 1 || length > maxRequestBytes) {
    request.resume()
    return problem(response, 413, "artwork")
  }
  let metadata
  let artwork
  try {
    const chunks = []
    for await (const chunk of request) chunks.push(chunk)
    const body = new Request(`http://${host}${path}`, {
      method: "POST",
      headers: { "Content-Type": request.headers["content-type"] ?? "" },
      body: Buffer.concat(chunks),
    })
    const form = await body.formData()
    const draft = form.get("design")
    artwork = form.get("artwork")
    if (
      typeof draft !== "string" ||
      draft.length > 16_000 ||
      typeof artwork === "string"
    ) {
      return problem(response, 422, "invalid")
    }
    if (artwork && (artwork.size === 0 || artwork.size > maxArtworkBytes)) {
      return problem(response, 422, "artwork")
    }
    metadata = Buffer.from(JSON.stringify(JSON.parse(draft)) + "\n")
  } catch {
    return problem(response, 422, "invalid")
  }
  try {
    const bytes = artwork
      ? Buffer.from(await artwork.arrayBuffer())
      : Buffer.alloc(0)
    const png = await render([], Buffer.concat([metadata, bytes]))
    send(response, 200, png, "image/png")
  } catch (error) {
    const code = error.message
    problem(
      response,
      errors.has(code) ? 422 : 503,
      errors.has(code) ? code : "unavailable"
    )
  }
})
server.listen(port, "127.0.0.1", () => {
  const address = server.address()
  process.stdout.write(`http://127.0.0.1:${address.port}\n`)
})
