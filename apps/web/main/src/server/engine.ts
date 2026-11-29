import "@tanstack/react-start/server-only"
import { z } from "zod"
import { env } from "./env"

const errorBody = z.object({
  key: z.string(),
  params: z.record(z.string(), z.union([z.string(), z.number()])),
})

export class EngineError extends Error {
  constructor(
    readonly status: number,
    readonly key: string,
    readonly params: Record<string, string | number> = {}
  ) {
    super(key)
  }
}

export async function engine<T = void>(
  path: string,
  body: unknown
): Promise<T> {
  let response: Response
  try {
    response = await fetch(env().SERVER_URL + path, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
      redirect: "error",
      signal: AbortSignal.timeout(10_000),
    })
  } catch {
    throw new EngineError(503, "error.portal.engineUnavailable")
  }
  if (!response.ok) {
    const parsed = errorBody.safeParse(await response.json().catch(() => null))
    if (parsed.success)
      throw new EngineError(
        response.status,
        parsed.data.key,
        parsed.data.params
      )
    throw new EngineError(503, "error.portal.engineUnavailable")
  }
  return (response.status === 204 ? undefined : await response.json()) as T
}
