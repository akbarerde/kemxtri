import { useRef } from "react"

/**
 * The version of a record a form started from, which the form sends as
 * `expectedVersion`. It stays put while the record changes under the form
 * (another user saved: this form's save must then be refused, not overwrite
 * theirs) and moves on by one for each save the form itself made.
 */
export function useBaseVersion(loaded: number | null) {
  const base = useRef(loaded)
  return {
    get: () => base.current,
    /** This form's own save went through. */
    saved: () => {
      if (base.current !== null) base.current += 1
    },
  }
}
