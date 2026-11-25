import { useQuery } from "@tanstack/react-query"
import { Link, useLocation } from "@tanstack/react-router"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { artworkQuery } from "@/features/artwork/queries"
import { dataQuery } from "@/features/dataset/queries"
import { useT } from "@/lib/i18n"

type Tab = "artwork" | "data" | "canvas"

interface WristbandTabsProps {
  projectId: string
  wristbandId: string
}

/**
 * The wristband's tabs: Artwork · Data · Canvas. The active tab follows the
 * URL; Canvas opens once there is artwork and data.
 */
export function WristbandTabs({ projectId, wristbandId }: WristbandTabsProps) {
  const t = useT()
  const pathname = useLocation({ select: (location) => location.pathname })
  const path = pathname.replace(/\/$/, "")
  const tab: Tab = path.endsWith("/data")
    ? "data"
    : path.endsWith("/canvas")
      ? "canvas"
      : "artwork"
  const params = { projectId, wristbandId }
  const artwork = useQuery(artworkQuery(wristbandId))
  const data = useQuery(dataQuery(wristbandId))
  const canvasReady =
    Boolean(artwork.data) &&
    data.data !== undefined &&
    data.data.source !== null

  return (
    <Tabs value={tab}>
      <TabsList>
        <TabsTrigger
          value="artwork"
          nativeButton={false}
          render={
            <Link
              to="/projects/$projectId/wristbands/$wristbandId/artwork"
              params={params}
            />
          }
        >
          {t("wristband.tab.artwork")}
        </TabsTrigger>
        <TabsTrigger
          value="data"
          nativeButton={false}
          render={
            <Link
              to="/projects/$projectId/wristbands/$wristbandId/data"
              params={params}
            />
          }
        >
          {t("wristband.tab.data")}
        </TabsTrigger>
        {canvasReady ? (
          <TabsTrigger
            value="canvas"
            nativeButton={false}
            render={
              <Link
                to="/projects/$projectId/wristbands/$wristbandId/canvas"
                params={params}
              />
            }
          >
            {t("wristband.tab.canvas")}
          </TabsTrigger>
        ) : (
          <Tooltip>
            <TooltipTrigger render={<span tabIndex={0} />}>
              <TabsTrigger value="canvas" disabled>
                {t("wristband.tab.canvas")}
              </TabsTrigger>
            </TooltipTrigger>
            <TooltipContent>{t("wristband.canvasNeeds")}</TooltipContent>
          </Tooltip>
        )}
      </TabsList>
    </Tabs>
  )
}
