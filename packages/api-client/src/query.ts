import { useMutation, useQueryClient } from "@tanstack/react-query"
import type {
  QueryClient,
  QueryKey,
  UseMutationOptions,
  UseMutationResult,
} from "@tanstack/react-query"

import type { Topic } from "./events.js"

let topicKeys: Record<Topic, QueryKey[]> | undefined
let guard: (() => boolean) | undefined

/**
 * Tells the client which query keys each server topic covers (an app keeps
 * the one table), and, optionally, whether a write may be sent right now.
 */
export function configureQueries(config: {
  topicKeys: Record<Topic, QueryKey[]>
  canWrite?: () => boolean
}) {
  topicKeys = config.topicKeys
  guard = config.canWrite
}

/** Invalidates every query a topic covers. */
export function invalidateTopic(client: QueryClient, topic: Topic) {
  return Promise.all(
    (topicKeys?.[topic] ?? []).map((queryKey) =>
      client.invalidateQueries({ queryKey })
    )
  )
}

type Options<TData, TVars> = Omit<
  UseMutationOptions<TData, Error, TVars>,
  "mutationFn" | "networkMode"
> & {
  /** The topics this write changes; their queries refetch on success. */
  topics?: ReadonlyArray<Topic>
}

/**
 * A mutation for a server write. A retry of the same write reuses its
 * `Idempotency-Key` (the client keeps it until the server has answered), so
 * a save the network cut off never creates a second document. Writes are
 * refused while the app knows it is offline, and the queries of the changed
 * topics refetch after success.
 */
export function useServerMutation<TData, TVars = void>(
  fn: (vars: TVars) => Promise<TData>,
  { topics = [], onSuccess, ...options }: Options<TData, TVars> = {}
): UseMutationResult<TData, Error, TVars> {
  const client = useQueryClient()
  return useMutation<TData, Error, TVars>({
    ...options,
    // The connection state is the app's to decide (`configureQueries`).
    networkMode: "always",
    mutationFn: (vars) => {
      if (guard && !guard()) {
        return Promise.reject(
          Object.assign(new Error("Offline"), {
            kind: "Database",
            message: "Could not reach the KEMXTRI server.",
            text: { key: "error.offline", params: {} },
          })
        )
      }
      return fn(vars)
    },
    onSuccess: async (data, vars, onMutateResult, context) => {
      await Promise.all(topics.map((topic) => invalidateTopic(client, topic)))
      return onSuccess?.(data, vars, onMutateResult, context)
    },
  })
}
