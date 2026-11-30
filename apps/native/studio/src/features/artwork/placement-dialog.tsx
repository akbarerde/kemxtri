import { useId, useState } from "react"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldLabel,
  FieldTitle,
} from "@workspace/ui/components/field"
import {
  RadioGroup,
  RadioGroupItem,
} from "@workspace/ui/components/radio-group"
import { Spinner } from "@workspace/ui/components/spinner"

import {
  BAND_HEIGHT_MM,
  BAND_WIDTH_MM,
  SHARP_DPI,
  describePlacement,
  dpiOf,
  place,
} from "./placement"
import type { ArtworkFileDto_Serialize } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"

type Choice = "fill" | "fit"

/** The file's natural size: mm of a PDF, px of an image. */
export function naturalSize(
  file: {
    widthMm: number | null
    heightMm: number | null
    widthPx: number | null
    heightPx: number | null
  },
  t: T
): { width: number; height: number; label: string } {
  if (file.widthPx !== null && file.heightPx !== null) {
    return {
      width: file.widthPx,
      height: file.heightPx,
      label: `${t.count(file.widthPx)} × ${t.count(file.heightPx)} px`,
    }
  }
  const width = file.widthMm ?? 0
  const height = file.heightMm ?? 0
  return {
    width,
    height,
    label: `${t.fixed(width)} × ${t.fixed(height)} mm`,
  }
}

/**
 * A to-scale sketch of the wristband (outline) and where the artwork lands
 * (filled), with the part that is cut shown dashed outside the band.
 */
export function PlacementSketch({
  width,
  height,
  fit,
}: {
  width: number
  height: number
  fit: Choice
}) {
  const clip = useId()
  const t = useT()
  const p = place(width, height, fit)
  const margin = 8
  const x = (BAND_WIDTH_MM - p.widthMm) / 2
  const y = (BAND_HEIGHT_MM - p.heightMm) / 2
  return (
    <svg
      viewBox={`${-margin} ${-margin} ${BAND_WIDTH_MM + margin * 2} ${BAND_HEIGHT_MM + margin * 2}`}
      className="w-full"
      role="img"
      aria-label={describePlacement(p, fit, t)}
    >
      <defs>
        <clipPath id={clip}>
          <rect width={BAND_WIDTH_MM} height={BAND_HEIGHT_MM} />
        </clipPath>
      </defs>
      <rect
        width={BAND_WIDTH_MM}
        height={BAND_HEIGHT_MM}
        className="fill-white"
      />
      <rect
        x={x}
        y={y}
        width={p.widthMm}
        height={p.heightMm}
        className="fill-muted-foreground"
        clipPath={`url(#${clip})`}
      />
      <rect
        x={x}
        y={y}
        width={p.widthMm}
        height={p.heightMm}
        fill="none"
        className="stroke-muted-foreground"
        strokeWidth={0.6}
        strokeDasharray="2 1.5"
      />
      <rect
        width={BAND_WIDTH_MM}
        height={BAND_HEIGHT_MM}
        fill="none"
        className="stroke-foreground"
        strokeWidth={0.8}
      />
    </svg>
  )
}

interface PlacementDialogProps {
  file: ArtworkFileDto_Serialize
  importing: boolean
  onImport: (fit: Choice) => void
  onCancel: () => void
}

/** Asks how artwork that is not 225 × 20 mm goes on the wristband. */
export function PlacementDialog({
  file,
  importing,
  onImport,
  onCancel,
}: PlacementDialogProps) {
  const [fit, setFit] = useState<Choice>("fill")
  const t = useT()
  const size = naturalSize(file, t)

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()}>
      <DialogContent className="sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{t("artwork.placeTitle")}</DialogTitle>
          <DialogDescription>
            {t("artwork.placeDescription", {
              file: file.fileName,
              size: size.label,
            })}
          </DialogDescription>
        </DialogHeader>
        <RadioGroup
          value={fit}
          onValueChange={(value) => {
            if (value === "fill" || value === "fit") setFit(value)
          }}
          className="grid gap-3 sm:grid-cols-2"
        >
          {(["fill", "fit"] as const).map((choice) => {
            const p = place(size.width, size.height, choice)
            const dpi =
              file.widthPx !== null ? dpiOf(file.widthPx, p.widthMm) : null
            return (
              <FieldLabel key={choice} htmlFor={`placement-${choice}`}>
                <Field orientation="horizontal">
                  <FieldContent>
                    <FieldTitle>
                      {choice === "fill" ? t("artwork.fill") : t("artwork.fit")}
                    </FieldTitle>
                    <FieldDescription>
                      {choice === "fill"
                        ? t("artwork.fillHelp")
                        : t("artwork.fitHelp")}
                    </FieldDescription>
                    <PlacementSketch
                      width={size.width}
                      height={size.height}
                      fit={choice}
                    />
                    <FieldDescription className="tabular-nums">
                      {describePlacement(p, choice, t)}
                      {dpi !== null &&
                        ` ${t(
                          Math.round(dpi) < SHARP_DPI
                            ? "artwork.dpiNoteLow"
                            : "artwork.dpiNote",
                          { dpi: Math.round(dpi) }
                        )}`}
                    </FieldDescription>
                  </FieldContent>
                  <RadioGroupItem value={choice} id={`placement-${choice}`} />
                </Field>
              </FieldLabel>
            )
          })}
        </RadioGroup>
        <DialogFooter>
          <Button variant="outline" onClick={onCancel}>
            {t("common.cancel")}
          </Button>
          <Button disabled={importing} onClick={() => onImport(fit)}>
            {importing && <Spinner data-icon="inline-start" />}
            {t("artwork.import")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
