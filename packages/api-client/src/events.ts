import { clientConfig, requestHeaders } from "./http.js"

const topics = [
  "partners",
  "inventory",
  "sales",
  "purchasing",
  "finance",
  "studio",
  "organizer",
  "users",
] as const
export type Topic = (typeof topics)[number]

interface Subscription {
  onTopic: (topic: Topic) => void
  /** Confirm the session before treating the connection as usable. */
  onConnect: (reconnecting: boolean) => Promise<boolean>
  /** Called with `true` when the stream is open and `false` when it ends or fails. */
  onStatus?: (connected: boolean) => void
}

const FIRST_RETRY_MS = 3000
const MAX_RETRY_MS = 30_000
const IDLE_TIMEOUT_MS = 60_000

export function subscribe({
  onTopic,
  onConnect,
  onStatus,
}: Subscription): () => void {
  const config = clientConfig()
  const subscription = new AbortController()
  const stopped = () => subscription.signal.aborted

  async function listen() {
    let retryMs = FIRST_RETRY_MS
    let gap = false

    while (!subscription.signal.aborted) {
      const connection = new AbortController()
      const signal = AbortSignal.any([subscription.signal, connection.signal])
      const endIdle = () => connection.abort()
      let idle = setTimeout(endIdle, IDLE_TIMEOUT_MS)
      try {
        const headers = requestHeaders(config)
        headers.set("accept", "text/event-stream")
        const response = await (config.fetch ?? fetch)(
          `${config.baseUrl}/api/v1/events`,
          {
            headers,
            signal,
            cache: "no-store",
            redirect: "error",
          }
        )
        if (response.status === 401) {
          config.onSignedOut()
          return
        }
        if (
          response.ok &&
          response.body &&
          response.headers
            .get("content-type")
            ?.startsWith("text/event-stream") &&
          (await onConnect(gap)) &&
          !stopped()
        ) {
          onStatus?.(true)
          retryMs = FIRST_RETRY_MS
          await readEvents(response.body, onTopic, () => {
            clearTimeout(idle)
            idle = setTimeout(endIdle, IDLE_TIMEOUT_MS)
          })
        }
      } catch {
        // Interrupted streams are repaired by invalidating the cache on reconnect.
      } finally {
        clearTimeout(idle)
        connection.abort()
        if (!stopped()) onStatus?.(false)
      }

      gap = true
      await wait(retryMs, subscription.signal)
      retryMs = Math.min(retryMs * 2, MAX_RETRY_MS)
    }
  }

  void listen()
  return () => subscription.abort()
}

async function readEvents(
  body: ReadableStream<Uint8Array>,
  onTopic: Subscription["onTopic"],
  onChunk: () => void
) {
  const reader = body.getReader()
  const decoder = new TextDecoder()
  let pending = ""
  let event = ""
  let data: string[] = []
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return
      onChunk()
      pending += decoder.decode(value, { stream: true })
      const lines = pending.split(/\r\n|\n|\r(?!$)/)
      pending = lines.pop() ?? ""
      for (const line of lines) {
        if (line === "") {
          const topic =
            event === "changed" ? readTopic(data.join("\n")) : undefined
          event = ""
          data = []
          if (topic) onTopic(topic)
        } else if (line.startsWith("event:")) {
          event = line.slice(6).replace(/^ /, "")
        } else if (line.startsWith("data:")) {
          data.push(line.slice(5).replace(/^ /, ""))
        }
      }
    }
  } finally {
    reader.releaseLock()
  }
}

function readTopic(data: string): Topic | undefined {
  try {
    const value: unknown = JSON.parse(data)
    if (typeof value === "object" && value !== null && "topic" in value) {
      const name = value.topic
      return topics.find((topic) => topic === name)
    }
  } catch {
    // A malformed notification carries no usable topic.
  }
}

function wait(ms: number, signal: AbortSignal) {
  return new Promise<void>((resolve) => {
    function finish() {
      clearTimeout(timer)
      signal.removeEventListener("abort", finish)
      resolve()
    }
    const timer = setTimeout(finish, ms)
    signal.addEventListener("abort", finish, { once: true })
    if (signal.aborted) finish()
  })
}
