import { useEffect, useRef } from "react"

import type { AlignEdge } from "./ops"
import type { CanvasEditor } from "./use-canvas-editor"

/** Whether keys typed here belong to a field. */
export function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  return (
    target.isContentEditable ||
    target.tagName === "INPUT" ||
    target.tagName === "TEXTAREA" ||
    target.tagName === "SELECT"
  )
}

/** Whether a dialog or menu has the keyboard. */
function inOverlay(target: EventTarget | null): boolean {
  return (
    target instanceof Element &&
    target.closest(
      '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]'
    ) !== null
  )
}

/** Focus on the page itself or the workspace, not on a control. */
const onCanvas = (target: EventTarget | null) =>
  target === document.body ||
  (target instanceof Element && target.closest("[data-workspace]") !== null)

const ALIGN_KEYS: Record<string, AlignEdge> = {
  l: "left",
  r: "right",
  t: "top",
  b: "bottom",
  c: "centerX",
  e: "centerY",
}

/** CorelDRAW-style shortcuts while the Canvas tab is open. */
export function useCanvasShortcuts(editor: CanvasEditor) {
  const latest = useRef(editor)
  useEffect(() => {
    latest.current = editor
  })

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const ed = latest.current
      if (
        event.defaultPrevented ||
        ed.dragging.current ||
        inOverlay(event.target)
      ) {
        return
      }
      const run = (action: () => void) => {
        event.preventDefault()
        action()
      }
      const key = event.key
      const ctrl = event.ctrlKey || event.metaKey

      if (ctrl && key.toLowerCase() === "s") return run(ed.save)
      if (isTyping(event.target)) return

      if (ctrl) {
        switch (key.toLowerCase()) {
          case "z":
            return run(event.shiftKey ? ed.redo : ed.undo)
          case "y":
            return run(ed.redo)
          case "a":
            return run(ed.selectAll)
          case "c":
            return run(ed.copy)
          case "x":
            return run(ed.cut)
          case "v":
            return run(ed.paste)
          case "d":
            return run(ed.duplicate)
          case "g":
            return run(ed.group)
          case "u":
            return run(ed.ungroup)
          case "=":
          case "+":
            return run(() => ed.zoomBy(1.25))
          case "-":
            return run(() => ed.zoomBy(0.8))
          case "0":
            return run(ed.fitPage)
          case "pageup":
            return run(() => ed.order("forward"))
          case "pagedown":
            return run(() => ed.order("backward"))
        }
        return
      }
      if (event.altKey) return

      const step = event.shiftKey ? 1 : 0.1
      switch (key) {
        case "Delete":
        case "Backspace":
          return run(ed.remove)
        case "Escape":
          if (ed.selection.length > 0) run(() => ed.select([]))
          return
        case "ArrowLeft":
          return run(() => ed.nudge(-step, 0))
        case "ArrowRight":
          return run(() => ed.nudge(step, 0))
        case "ArrowUp":
          return run(() => ed.nudge(0, -step))
        case "ArrowDown":
          return run(() => ed.nudge(0, step))
        case "Tab":
          // Tab still moves focus between the panel's controls.
          if (onCanvas(event.target)) {
            run(() => ed.selectNext(event.shiftKey ? -1 : 1))
          }
          return
        case "PageUp":
          if (event.shiftKey) run(() => ed.order("front"))
          return
        case "PageDown":
          if (event.shiftKey) run(() => ed.order("back"))
          return
        case "F4":
          return run(event.shiftKey ? ed.fitPage : ed.fitAll)
        case "F2":
          if (event.shiftKey) run(ed.fitSelection)
          return
        case "+":
        case "=":
          return run(() => ed.zoomBy(1.25))
        case "-":
          return run(() => ed.zoomBy(0.8))
      }
      if (event.shiftKey || ed.selection.length === 0) return
      const letter = key.toLowerCase()
      const edge = ALIGN_KEYS[letter] as AlignEdge | undefined
      if (edge) return run(() => ed.align(edge))
      if (letter === "p") return run(ed.centerOnPage)
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [])
}
