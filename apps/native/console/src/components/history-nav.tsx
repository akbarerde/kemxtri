import { useEffect, useRef, useState } from "react"
import { useRouter } from "@tanstack/react-router"
import { IconArrowLeft, IconArrowRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"

import {
  canGoBack,
  canGoForward,
  moveTo,
  parseTrail,
  replaceCurrent,
  startTrail,
  visit,
} from "@/lib/history-trail"
import type { Trail } from "@/lib/history-trail"

/** Kept in sessionStorage so a reload keeps the trail. */
const TRAIL_KEY = "kemxtri.history.trail"

function loadTrail(current: string): Trail {
  try {
    const stored = parseTrail(
      JSON.parse(sessionStorage.getItem(TRAIL_KEY) ?? "null")
    )
    if (stored && stored.entries[stored.cursor] === current) return stored
  } catch {
    // Unreadable storage: start a new trail.
  }
  return startTrail(current)
}

function saveTrail(trail: Trail) {
  try {
    sessionStorage.setItem(TRAIL_KEY, JSON.stringify(trail))
  } catch {
    // Without storage, the trail lasts until the next reload.
  }
}

/**
 * Follows the router and keeps the trail. Back and Forward replace the
 * current history entry, so only the trail decides where they lead.
 */
function useTrail() {
  const router = useRouter()
  const { history } = router
  const [trail, setTrail] = useState(() => loadTrail(history.location.href))
  // The trail index a Back/Forward navigation is heading to.
  const pending = useRef<number | null>(null)

  useEffect(
    () =>
      history.subscribe(({ action }) => {
        const href = history.location.href
        const target = pending.current
        pending.current = null
        setTrail((previous) => {
          let next: Trail
          if (target !== null && previous.entries[target] === href) {
            next = { ...previous, cursor: target }
          } else if (action.type === "PUSH") {
            next = visit(previous, href)
          } else if (action.type === "REPLACE") {
            next = replaceCurrent(previous, href)
          } else {
            // The browser's own Back/Forward (a mouse button, Alt+Arrow).
            next = moveTo(previous, href)
          }
          saveTrail(next)
          return next
        })
      }),
    [history]
  )

  const go = (index: number) => {
    if (index < 0 || index >= trail.entries.length) return
    const href = trail.entries[index]
    pending.current = index
    void router.navigate({ href, replace: true })
  }

  return {
    canGoBack: canGoBack(trail),
    canGoForward: canGoForward(trail),
    back: () => go(trail.cursor - 1),
    forward: () => go(trail.cursor + 1),
  }
}

/**
 * Back and Forward through the pages visited in this window. Each page is
 * in the trail once, so the buttons never cycle between the same pages, and
 * Dashboard and Projects are end points (Back is off there).
 */
export function HistoryNav({ className }: { className?: string }) {
  const trail = useTrail()

  return (
    <div
      data-slot="history-nav"
      className={cn("flex items-center gap-1", className)}
    >
      <Button
        variant="ghost"
        size="icon"
        className="cursor-pointer"
        aria-label="Back"
        title="Back"
        disabled={!trail.canGoBack}
        onClick={trail.back}
      >
        <IconArrowLeft />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="cursor-pointer"
        aria-label="Forward"
        title="Forward"
        disabled={!trail.canGoForward}
        onClick={trail.forward}
      >
        <IconArrowRight />
      </Button>
    </div>
  )
}
