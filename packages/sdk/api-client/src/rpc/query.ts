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
let useGuard: () => boolean = () => true

/**
 * Tells the client which query keys each server topic covers (an app keeps
 * the one table), and how it knows whether writes may be sent right now:
 * `canWrite` for code, `useCanWrite` for components (a hook).
 */
export function configureQueries(config: {
  topicKeys: Record<Topic, QueryKey[]>
  canWrite?: () => boolean
  useCanWrite?: () => boolean
}) {
  topicKeys = config.topicKeys
  guard = config.canWrite
  if (config.useCanWrite) useGuard = config.useCanWrite
}

/** Invalidates every query a topic covers. */
export function invalidateTopic(client: QueryClient, topic: Topic) {
  return Promise.all(
    (topicKeys?.[topic] ?? []).map((queryKey) =>
      client.invalidateQueries({ queryKey })
    )
  )
}

/**
 * `useMutation` for a server write. While the app knows it is offline,
 * `isPending` stays true, so every button that waits on the write is
 * disabled, and the write is refused if it is started anyway.
 */
export function useWriteMutation<
  TData,
  TVars,
  TError = Error,
  TContext = unknown,
>(
  options: UseMutationOptions<TData, TError, TVars, TContext>
): UseMutationResult<TData, TError, TVars, TContext> {
  const canWrite = useGuard()
  const mutation = useMutation<TData, TError, TVars, TContext>({
    ...options,
    // The connection state is the app's to decide (`configureQueries`).
    networkMode: "always",
    mutationFn: options.mutationFn
      ? (vars, context) => {
          if (guard && !guard()) {
            return Promise.reject(
              Object.assign(new Error("Offline"), {
                kind: "Database",
                message: "Could not reach the KEMXTRI server.",
                text: { key: "error.offline", params: {} },
              })
            )
          }
          return options.mutationFn!(vars, context)
        }
      : undefined,
  })
  return canWrite
    ? mutation
    : ({ ...mutation, isPending: true } as typeof mutation)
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
 * a save the network cut off never creates a second document. The queries of
 * the changed topics refetch after success.
 */
export function useServerMutation<TData, TVars = void>(
  fn: (vars: TVars) => Promise<TData>,
  { topics = [], onSuccess, ...options }: Options<TData, TVars> = {}
): UseMutationResult<TData, Error, TVars> {
  const client = useQueryClient()
  return useWriteMutation<TData, TVars, Error>({
    ...options,
    mutationFn: fn,
    onSuccess: async (data, vars, onMutateResult, context) => {
      await Promise.all(topics.map((topic) => invalidateTopic(client, topic)))
      return onSuccess?.(data, vars, onMutateResult, context)
    },
  })
}
