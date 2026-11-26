import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Kbd, KbdGroup } from "@workspace/ui/components/kbd"

import { useT } from "@/lib/i18n"
import type { MessageKey, T } from "@/lib/i18n"

/** Mouse words in keys, in the UI language ("Shift+Click"). */
const WORDS: Record<string, MessageKey> = {
  Click: "canvas.key.click",
  Drag: "canvas.key.drag",
  Wheel: "canvas.key.wheel",
  Space: "canvas.key.space",
}
const keyLabel = (key: string, t: T) =>
  key
    .split("+")
    .map((part) => {
      const word = WORDS[part] as MessageKey | undefined
      return word ? t(word) : part
    })
    .join("+")

const SECTIONS: Array<{
  title: MessageKey
  rows: Array<[MessageKey, Array<string>]>
}> = [
  {
    title: "canvas.sc.select",
    rows: [
      ["canvas.sc.click", ["Click"]],
      ["canvas.sc.clickAgain", ["Click", "Click"]],
      ["canvas.sc.addToSelection", ["Shift+Click"]],
      ["canvas.sc.inGroup", ["Ctrl+Click"]],
      ["canvas.sc.marquee", ["Drag"]],
      ["canvas.selectAll", ["Ctrl+A"]],
      ["canvas.sc.nextObject", ["Tab", "Shift+Tab"]],
      ["canvas.sc.deselect", ["Esc"]],
    ],
  },
  {
    title: "canvas.sc.transform",
    rows: [
      ["canvas.sc.nudge", ["←↑→↓"]],
      ["canvas.sc.nudgeMore", ["Shift+←↑→↓"]],
      ["canvas.sc.straight", ["Ctrl+Drag"]],
      ["canvas.sc.fromCenter", ["Shift+Drag"]],
      ["canvas.sc.noSnap", ["Alt+Drag"]],
    ],
  },
  {
    title: "canvas.sc.edit",
    rows: [
      ["canvas.undo", ["Ctrl+Z"]],
      ["canvas.redo", ["Ctrl+Y", "Ctrl+Shift+Z"]],
      ["canvas.cut", ["Ctrl+X"]],
      ["canvas.copy", ["Ctrl+C"]],
      ["canvas.paste", ["Ctrl+V"]],
      ["canvas.duplicate", ["Ctrl+D"]],
      ["common.delete", ["Del"]],
      ["common.save", ["Ctrl+S"]],
    ],
  },
  {
    title: "canvas.arrange",
    rows: [
      ["canvas.group", ["Ctrl+G"]],
      ["canvas.ungroup", ["Ctrl+U"]],
      ["canvas.toFront", ["Shift+PgUp"]],
      ["canvas.forward", ["Ctrl+PgUp"]],
      ["canvas.backward", ["Ctrl+PgDn"]],
      ["canvas.toBack", ["Shift+PgDn"]],
      ["canvas.align.left", ["L"]],
      ["canvas.align.right", ["R"]],
      ["canvas.align.top", ["T"]],
      ["canvas.align.bottom", ["B"]],
      ["canvas.align.centerX", ["C"]],
      ["canvas.align.centerY", ["E"]],
      ["canvas.centerOnWristband", ["P"]],
    ],
  },
  {
    title: "canvas.sc.view",
    rows: [
      ["canvas.sc.zoomWheel", ["Wheel"]],
      ["canvas.sc.panSideways", ["Shift+Wheel"]],
      ["canvas.sc.panUpDown", ["Alt+Wheel"]],
      ["canvas.sc.pan", ["Space+Drag"]],
      ["canvas.zoomIn", ["Ctrl++"]],
      ["canvas.zoomOut", ["Ctrl+−"]],
      ["canvas.zoomPage", ["Shift+F4", "Ctrl+0"]],
      ["canvas.zoomAll", ["F4"]],
      ["canvas.zoomSelection", ["Shift+F2"]],
      ["canvas.sc.guide", ["Drag"]],
    ],
  },
]

/** Every shortcut of the canvas, CorelDRAW's where it has one. */
export function ShortcutsDialog({
  open,
  onOpenChange,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>{t("canvas.shortcuts")}</DialogTitle>
          <DialogDescription>{t("canvas.sc.description")}</DialogDescription>
        </DialogHeader>
        <div className="grid max-h-[65vh] gap-x-8 gap-y-5 overflow-y-auto pr-1 sm:grid-cols-2">
          {SECTIONS.map((section) => (
            <section key={section.title} className="flex flex-col gap-1.5">
              <h3 className="text-sm font-medium">{t(section.title)}</h3>
              <dl className="flex flex-col gap-1 text-sm">
                {section.rows.map(([label, keys]) => (
                  <div
                    key={label}
                    className="flex items-center justify-between gap-3"
                  >
                    <dt className="text-muted-foreground">{t(label)}</dt>
                    <dd>
                      <KbdGroup>
                        {keys.map((key, i) => (
                          <Kbd key={`${i}-${key}`}>{keyLabel(key, t)}</Kbd>
                        ))}
                      </KbdGroup>
                    </dd>
                  </div>
                ))}
              </dl>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  )
}
