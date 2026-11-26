import {
  IconAlignCenter,
  IconAlignLeft,
  IconAlignRight,
} from "@tabler/icons-react"
import { Separator } from "@workspace/ui/components/separator"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { LIMITS, clampElement } from "./element"
import type { Align, Font } from "./element"
import { NumberField } from "./number-field"
import type { CanvasEditor } from "./use-canvas-editor"
import { useT } from "@/lib/i18n"

const FONTS: Array<{ value: Font; label: string }> = [
  { value: "geistMonoBold", label: "Geist Mono Bold" },
  { value: "geistBold", label: "Geist Bold" },
]

export function TextProperties({ editor }: { editor: CanvasEditor }) {
  const t = useT()
  const { selected, readOnly } = editor
  const [first] = selected
  const single = selected.length === 1 ? first.kind : null
  const caption = single?.kind === "qr" ? single.caption : null
  const text =
    single?.kind === "text"
      ? single
      : caption
        ? { ...caption, sizePt: caption.sizePt * first.widthMm }
        : null
  if (!text) return null

  return (
    <div
      className="flex shrink-0 items-center gap-1"
      role="group"
      aria-label={t("canvas.textProperties")}
    >
      <TextFields
        key={first.id}
        id={`el-${first.id}`}
        text={text}
        readOnly={readOnly}
        onChange={(patch) => {
          if (caption) {
            const { sizePt, ...style } = patch
            const [min, max] = LIMITS.sizePt
            editor.updateOne({
              ...first,
              kind: {
                kind: "qr",
                caption: {
                  ...caption,
                  ...style,
                  sizePt:
                    sizePt === undefined
                      ? caption.sizePt
                      : Math.min(max, Math.max(min, sizePt)) / first.widthMm,
                },
              },
            })
          } else if (single?.kind === "text") {
            editor.updateOne(
              clampElement({ ...first, kind: { ...single, ...patch } })
            )
          }
        }}
      />
      <Separator
        orientation="vertical"
        className="mx-1 h-5 data-vertical:self-center"
      />
    </div>
  )
}

function TextFields({
  id,
  text,
  readOnly,
  onChange,
}: {
  id: string
  text: { font: Font; sizePt: number; align: Align }
  readOnly: boolean
  onChange: (patch: Partial<typeof text>) => void
}) {
  const t = useT()
  return (
    <>
      <Select
        value={text.font}
        onValueChange={(font) => {
          if (font === "geistMonoBold" || font === "geistBold") {
            onChange({ font })
          }
        }}
        items={FONTS}
        disabled={readOnly}
      >
        <SelectTrigger
          id={`${id}-font`}
          aria-label={t("canvas.font")}
          size="sm"
          className="w-32 text-xs @3xl/editor:w-36"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectGroup>
            {FONTS.map((font) => (
              <SelectItem
                key={font.value}
                value={font.value}
                className="text-xs"
              >
                {font.label}
              </SelectItem>
            ))}
          </SelectGroup>
        </SelectContent>
      </Select>
      <div className="w-16">
        <NumberField
          id={`${id}-size-pt`}
          label={t("canvas.size")}
          unit="pt"
          digits={2}
          compact
          value={text.sizePt}
          disabled={readOnly}
          onChange={(sizePt) => onChange({ sizePt })}
        />
      </div>
      <ToggleGroup
        aria-label={t("canvas.alignment")}
        variant="outline"
        size="sm"
        spacing={0}
        disabled={readOnly}
        value={[text.align]}
        onValueChange={(next: Array<unknown>) => {
          const align = next[0]
          if (align === "left" || align === "center" || align === "right") {
            onChange({ align })
          }
        }}
      >
        {(
          [
            ["left", IconAlignLeft, "canvas.alignLeft"],
            ["center", IconAlignCenter, "canvas.alignCenter"],
            ["right", IconAlignRight, "canvas.alignRight"],
          ] as const
        ).map(([align, Icon, message]) => (
          <Tooltip key={align}>
            <TooltipTrigger
              render={<ToggleGroupItem value={align} className="w-7 px-0" />}
              aria-label={t(message)}
            >
              <Icon aria-hidden />
            </TooltipTrigger>
            <TooltipContent>{t(message)}</TooltipContent>
          </Tooltip>
        ))}
      </ToggleGroup>
    </>
  )
}
