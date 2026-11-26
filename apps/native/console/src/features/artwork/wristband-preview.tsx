import { useRef } from "react"
import { useQuery } from "@tanstack/react-query"
import { Skeleton } from "@workspace/ui/components/skeleton"
import { cn } from "@workspace/ui/lib/utils"

import { previewQuery } from "./queries"
import type { SecurityCutDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useRenderWidth } from "@/lib/use-render-width"
import { useT } from "@/lib/i18n"

interface WristbandPreviewProps {
  wristbandId: string
  name: string
  /** Changes whenever settings or artwork change. */
  revision: string
  /** Shades the 25 mm security-cut zone at this end. */
  securityCut?: SecurityCutDto
}

/** The wristband exactly as it will print, rendered by the engine. */
export function WristbandPreview({
  wristbandId,
  name,
  revision,
  securityCut,
}: WristbandPreviewProps) {
  const container = useRef<HTMLDivElement>(null)
  const widthPx = useRenderWidth(container)
  const t = useT()

  const preview = useQuery({
    ...previewQuery(wristbandId, widthPx, revision),
    enabled: widthPx > 0,
  })

  return (
    <div ref={container} className="w-full">
      {preview.data ? (
        <div className="relative">
          <img
            src={`data:image/png;base64,${preview.data.pngBase64}`}
            alt={t("artwork.previewOf", { name })}
            className="aspect-225/20 w-full rounded-sm ring-1 ring-foreground/10 motion-safe:animate-in motion-safe:duration-200 motion-safe:fade-in-0"
          />
          {securityCut && (
            <div
              data-slot="security-cut-zone"
              className={cn(
                "absolute inset-y-0 flex w-[11.111%] items-center justify-center bg-[repeating-linear-gradient(135deg,var(--color-destructive)_0_1px,transparent_1px_6px)] ring-1 ring-destructive/60 ring-inset",
                securityCut === "left"
                  ? "left-0 rounded-l-sm"
                  : "right-0 rounded-r-sm"
              )}
            >
              <span className="rounded-sm bg-background/85 px-1 text-[10px] font-medium text-destructive">
                {t("wristband.securityCut")}
              </span>
            </div>
          )}
        </div>
      ) : preview.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {commandErrorMessage(preview.error)}
        </p>
      ) : (
        <Skeleton className="aspect-225/20 w-full rounded-sm" />
      )}
    </div>
  )
}
