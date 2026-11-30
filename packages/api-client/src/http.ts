import type { CommandError } from "./commands.gen.js"

export interface ClientConfig {
  baseUrl: string
  getToken: () => string | null
  deviceId: string
  onSignedOut: () => void
  /** Sends the requests. Desktop apps pass the Tauri HTTP client, which sends no `Origin`. */
  fetch?: typeof fetch
}

export interface CallOptions {
  idempotencyKey?: string
}

let options: ClientConfig | undefined

export function configure(config: ClientConfig) {
  options = { ...config, baseUrl: config.baseUrl.replace(/\/+$/, "") }
}

export function clientConfig() {
  if (!options)
    throw new Error("Configure the KEMXTRI API client before using it.")
  return options
}

export function requestHeaders(config: ClientConfig) {
  const headers = new Headers({ "x-device-id": config.deviceId })
  const token = config.getToken()
  if (token) headers.set("authorization", `Bearer ${token}`)
  return headers
}

export async function call<T>(
  command: string,
  args: Record<string, unknown>,
  request: CallOptions = {}
): Promise<T> {
  const config = clientConfig()
  const headers = requestHeaders(config)
  headers.set("content-type", "application/json")
  if (request.idempotencyKey !== undefined)
    headers.set("idempotency-key", request.idempotencyKey)
  const payload = JSON.stringify(args)

  let response: Response
  try {
    response = await (config.fetch ?? fetch)(
      `${config.baseUrl}/api/v1/rpc/${encodeURIComponent(command)}`,
      {
        method: "POST",
        headers,
        body: payload,
        signal: AbortSignal.timeout(30_000),
        redirect: "error",
      }
    )
  } catch {
    throw offline()
  }
  if (response.status === 401) config.onSignedOut()

  const body: unknown = await response.json().catch(() => undefined)
  if (response.ok && body !== undefined) return body as T
  if (!response.ok && isCommandError(body)) throw body
  if (response.status === 401) {
    throw {
      kind: "Unauthorized",
      message: "Sign in to continue.",
      text: { key: "error.auth.signedOut", params: {} },
    } satisfies CommandError
  }
  throw offline()
}

function offline(): CommandError {
  return {
    kind: "Database",
    message: "Could not reach the KEMXTRI server.",
    text: { key: "error.offline", params: {} },
  }
}

const errorKinds = new Set<unknown>([
  "Validation",
  "NotFound",
  "Conflict",
  "Unauthorized",
  "Forbidden",
  "Database",
  "Render",
])

function isCommandError(value: unknown): value is CommandError {
  if (
    typeof value !== "object" ||
    value === null ||
    !("kind" in value) ||
    !errorKinds.has(value.kind) ||
    !("message" in value) ||
    typeof value.message !== "string" ||
    !("text" in value)
  ) {
    return false
  }
  if (
    (value.kind === "Validation" || value.kind === "Conflict") &&
    (!("field" in value) || typeof value.field !== "string")
  ) {
    return false
  }
  const { text } = value
  return (
    typeof text === "object" &&
    text !== null &&
    "key" in text &&
    typeof text.key === "string" &&
    "params" in text &&
    typeof text.params === "object" &&
    text.params !== null &&
    !Array.isArray(text.params)
  )
}
