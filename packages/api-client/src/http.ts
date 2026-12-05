import type { CommandError } from "./commands.gen.js"
import { writeCommands } from "./commands.gen.js"

export interface ClientConfig {
  baseUrl: string
  getToken: () => string | null
  deviceId: string
  onSignedOut: () => void
  /** Sends the requests. Desktop apps pass the Tauri HTTP client, which sends no `Origin`. */
  fetch?: typeof fetch
}

export interface CallOptions {
  /** Overrides the key the client makes for a write. */
  idempotencyKey?: string
}

// A write is sent with an `Idempotency-Key`, and a retry of the same write
// reuses it, so a save the network cut off never lands twice. The key is kept
// per command and arguments until the server has answered for good (any
// answer below 500, or a replay): a call whose outcome is unknown — no
// connection, a timeout, a server failure — keeps it for the retry.
interface PendingWrite {
  key: string
  useRpc: boolean
}

const pendingKeys = new Map<string, PendingWrite>()
const MAX_PENDING_KEYS = 200

function writeKey(
  command: string,
  payload: string
): [PendingWrite, () => void] {
  const id = `${command} ${payload}`
  let write = pendingKeys.get(id)
  if (!write) {
    write = { key: crypto.randomUUID(), useRpc: false }
    pendingKeys.set(id, write)
    if (pendingKeys.size > MAX_PENDING_KEYS) {
      const oldest = pendingKeys.keys().next().value
      if (oldest !== undefined) pendingKeys.delete(oldest)
    }
  }
  return [
    write,
    () => {
      if (pendingKeys.get(id) === write) pendingKeys.delete(id)
    },
  ]
}

let options: ClientConfig | undefined
let markConfigured: () => void = () => {}
const configured = new Promise<void>((resolve) => {
  markConfigured = resolve
})

export function configure(config: ClientConfig) {
  options = { ...config, baseUrl: config.baseUrl.replace(/\/+$/, "") }
  markConfigured()
}

/**
 * Resolves once an app has called `configure`. Route loaders and queries can
 * start before the sign-in code has read the server address; their calls wait.
 */
export function whenConfigured(): Promise<void> {
  return configured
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
  const { response } = await withCommandRequest(
    command,
    args,
    async (context) => ({
      response: await fetchRpc(command, context),
    }),
    request
  )
  return readRpcResponse<T>(response)
}

interface CommandRequest {
  config: ClientConfig
  headers: Headers
  payload: string
  retry?: Pick<PendingWrite, "useRpc">
}

export function fetchRpc(
  command: string,
  { config, headers, payload }: CommandRequest
) {
  return (config.fetch ?? fetch)(
    `${config.baseUrl}/api/v1/rpc/${encodeURIComponent(command)}`,
    {
      method: "POST",
      headers,
      body: payload,
      signal: AbortSignal.timeout(30_000),
      redirect: "error",
    }
  )
}

/** Share the session, write key and retry lifecycle across RPC and Core. */
export async function withCommandRequest<T extends { response?: Response }>(
  command: string,
  args: Record<string, unknown>,
  send: (context: CommandRequest) => Promise<T>,
  request: CallOptions = {}
): Promise<T> {
  await whenConfigured()
  const config = clientConfig()
  const headers = requestHeaders(config)
  headers.set("content-type", "application/json")
  const payload = JSON.stringify(args)
  let retry: PendingWrite | undefined
  let settle = () => {}
  if (request.idempotencyKey !== undefined) {
    headers.set("idempotency-key", request.idempotencyKey)
  } else if (writeCommands.has(command)) {
    const [write, forget] = writeKey(command, payload)
    retry = write
    headers.set("idempotency-key", write.key)
    settle = forget
  }

  let result: T
  try {
    result = await send({ config, headers, payload, retry })
  } catch {
    throw offline()
  }
  const { response } = result
  if (!response) throw offline()
  if (response.status < 500) settle()
  if (response.status === 401) config.onSignedOut()
  return result
}

export async function readRpcResponse<T>(response: Response): Promise<T> {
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
