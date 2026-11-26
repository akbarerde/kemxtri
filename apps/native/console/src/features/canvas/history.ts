import { useCallback, useRef, useState } from "react"

const LIMIT = 100
/** Edits with the same key this close together are one undo step. */
const MERGE_MS = 1500

interface State<T> {
  past: Array<T>
  present: T
  future: Array<T>
  /** The key of the last `set`, for merging. */
  key: string | null
  at: number
}

export interface History<T> {
  present: T
  canUndo: boolean
  canRedo: boolean
  /** One undo step; consecutive sets with the same `key` merge. */
  set: (next: T, key?: string) => void
  undo: () => void
  redo: () => void
  /** A drag starts from `value`: its previews become one step on `commit`. */
  begin: (value: T) => void
  preview: (next: T) => void
  commit: () => void
  /** Drops the drag's previews. */
  cancel: () => void
}

/** Undo and redo over a value; `same` tells when nothing changed. */
export function useHistory<T>(
  initial: T,
  same: (a: T, b: T) => boolean
): History<T> {
  const [state, setState] = useState<State<T>>(() => ({
    past: [],
    present: initial,
    future: [],
    key: null,
    at: 0,
  }))
  // The value when the current drag started.
  const snapshot = useRef<{ value: T } | null>(null)

  const set = useCallback(
    (next: T, key?: string) => {
      const now = Date.now()
      setState((s) => {
        if (same(next, s.present)) return s
        const merge =
          key !== undefined && key === s.key && now - s.at < MERGE_MS
        return {
          past: merge ? s.past : [...s.past, s.present].slice(-LIMIT),
          present: next,
          future: [],
          key: key ?? null,
          at: now,
        }
      })
    },
    [same]
  )

  const undo = useCallback(() => {
    setState((s) => {
      const previous = s.past.at(-1)
      if (previous === undefined) return s
      return {
        past: s.past.slice(0, -1),
        present: previous,
        future: [s.present, ...s.future],
        key: null,
        at: 0,
      }
    })
  }, [])

  const redo = useCallback(() => {
    setState((s) => {
      const [next, ...rest] = s.future
      if (next === undefined) return s
      return {
        past: [...s.past, s.present].slice(-LIMIT),
        present: next,
        future: rest,
        key: null,
        at: 0,
      }
    })
  }, [])

  const begin = useCallback((value: T) => {
    snapshot.current = { value }
  }, [])

  const preview = useCallback((next: T) => {
    setState((s) => (s.present === next ? s : { ...s, present: next }))
  }, [])

  const commit = useCallback(() => {
    const start = snapshot.current
    snapshot.current = null
    if (!start) return
    setState((s) =>
      same(start.value, s.present)
        ? { ...s, present: start.value }
        : {
            past: [...s.past, start.value].slice(-LIMIT),
            present: s.present,
            future: [],
            key: null,
            at: 0,
          }
    )
  }, [same])

  const cancel = useCallback(() => {
    const start = snapshot.current
    snapshot.current = null
    if (start) setState((s) => ({ ...s, present: start.value }))
  }, [])

  return {
    present: state.present,
    canUndo: state.past.length > 0,
    canRedo: state.future.length > 0,
    set,
    undo,
    redo,
    begin,
    preview,
    commit,
    cancel,
  }
}
