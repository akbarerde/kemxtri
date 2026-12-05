import {
  fetchRpc,
  readRpcResponse,
  withCommandRequest,
} from "@workspace/api-client"
import type { CommandError, ItemDto, MessageDto } from "@workspace/api-client"
import { createInventoryItem } from "@workspace/core-api-client"
import type {
  ItemInput,
  Problem,
  ProblemParam,
} from "@workspace/core-api-client"

const command = "add_inventory_item"

function confirmedItem(item: ItemDto | null | undefined): ItemDto {
  if (typeof item?.id !== "string" || !item.id) {
    // Leave the retry key pending because the write may have committed.
    throw new Error("Missing item in the inventory write response")
  }
  return item
}

export async function createItem(
  input: ItemInput
): Promise<{ item: ItemDto; requestId?: string }> {
  const attempt = await withCommandRequest(
    command,
    { input },
    async (commandRequest) => {
      const { config, headers, retry } = commandRequest
      const legacy = async () => {
        const response = await fetchRpc(command, commandRequest)
        const item = response.ok
          ? confirmedItem((await response.json()) as ItemDto | null)
          : undefined
        return { transport: "rpc" as const, response, item }
      }
      if (retry?.useRpc) return legacy()
      const authorization = headers.get("authorization")
      const result = await createInventoryItem({
        baseUrl: `${config.baseUrl}/v1`,
        fetch: (resource, init) => {
          const request = new Request(resource, init)
          // Tauri reads cancellation and redirect options from the init object.
          const options = {
            headers: request.headers,
            signal: request.signal,
            redirect: request.redirect,
            maxRedirections: 0,
          }
          return (config.fetch ?? fetch)(request, options)
        },
        body: input,
        headers: {
          "Idempotency-Key": headers.get("idempotency-key") ?? "",
          "X-Device-Id": config.deviceId,
          ...(authorization && { Authorization: authorization }),
        },
        signal: AbortSignal.timeout(30_000),
        redirect: "error",
      })
      const { response } = result
      if (response?.ok) confirmedItem(result.data)
      if (
        (response?.status === 404 || response?.status === 405) &&
        !response.headers
          .get("content-type")
          ?.startsWith("application/problem+json")
      ) {
        // Keep retrying on RPC if that server might already have committed.
        if (retry) retry.useRpc = true
        return legacy()
      }
      return { transport: "core" as const, ...result }
    }
  )

  if (attempt.transport === "rpc")
    return {
      item: attempt.item ?? (await readRpcResponse<ItemDto>(attempt.response)),
    }
  if (attempt.data)
    return {
      item: attempt.data,
      requestId: attempt.response?.headers.get("x-request-id") ?? undefined,
    }
  throw commandError(attempt.error, attempt.response?.status)
}

function messageParams(
  values: Record<string, ProblemParam> | undefined
): MessageDto["params"] {
  return Object.fromEntries(
    Object.entries(values ?? {}).map(([key, value]) => {
      if (typeof value === "number") return [key, { number: value }]
      if (typeof value === "string") return [key, { text: value }]
      return [
        key,
        { message: { key: value.key, params: messageParams(value.params) } },
      ]
    })
  )
}

function commandError(
  problem: Problem,
  status?: number
): CommandError & { requestId?: string } {
  const message =
    problem.detail || "Inventory could not complete the operation."
  const params = messageParams(problem.params)
  const text = { key: problem.code || "error.database", params }
  if (text.key === "error.database") params.detail = { text: message }
  const requestId = problem.request_id
  switch (status) {
    case 401:
      return { kind: "Unauthorized", message, text, requestId }
    case 403:
      return { kind: "Forbidden", message, text, requestId }
    case 404:
      return { kind: "NotFound", message, text, requestId }
    case 409:
      return {
        kind: "Conflict",
        field: problem.field ?? "args",
        message,
        text,
        requestId,
      }
    case 422:
      return {
        kind: "Validation",
        field: problem.field ?? "args",
        message,
        text,
        requestId,
      }
    default:
      return { kind: "Database", message, text, requestId }
  }
}
