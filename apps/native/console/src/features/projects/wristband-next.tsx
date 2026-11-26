import { useQuery } from "@tanstack/react-query"
import { Link, useLocation } from "@tanstack/react-router"
import { IconArrowRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"

import { artworkQuery } from "@/features/artwork/queries"
import { dataQuery } from "@/features/dataset/queries"
import { useT } from "@/lib/i18n"

export function WristbandNext({
  projectId,
  wristbandId,
}: {
  projectId: string
  wristbandId: string
}) {
  const t = useT()
  const pathname = useLocation({ select: (location) => location.pathname })
  const path = pathname.replace(/\/$/, "")
  const artwork = useQuery(artworkQuery(wristbandId))
  const data = useQuery(dataQuery(wristbandId))

  if (path.endsWith("/canvas")) return null

  const next = path.endsWith("/data") ? "canvas" : "data"
  const canAdvance = Boolean(
    artwork.data && (next === "data" || data.data?.source)
  )

  return (
    <footer className="sticky bottom-0 z-20 -mx-4 mt-auto -mb-4 flex min-h-[calc(var(--header-height)+1px)] shrink-0 flex-wrap items-center justify-end gap-x-3 gap-y-1 border-t bg-background px-4 py-2 lg:-mx-6 lg:-mb-6 lg:px-6">
      {!canAdvance && (
        <p className="mr-auto text-sm text-muted-foreground">
          {t(
            next === "data"
              ? "wristband.nextNeedsArtwork"
              : "wristband.canvasNeeds"
          )}
        </p>
      )}
      <Button
        disabled={!canAdvance}
        nativeButton={!canAdvance}
        render={
          canAdvance ? (
            <Link
              to={`/projects/$projectId/wristbands/$wristbandId/${next}`}
              params={{ projectId, wristbandId }}
            />
          ) : undefined
        }
      >
        {t("wristband.next")}
        <IconArrowRight data-icon="inline-end" />
      </Button>
    </footer>
  )
}
