import { Link, useLocation } from "@tanstack/react-router"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"

type Tab = "artwork" | "data"

interface WristbandTabsProps {
  projectId: string
  wristbandId: string
}

/** The wristband's tabs: Artwork · Data. The active tab follows the URL. */
export function WristbandTabs({ projectId, wristbandId }: WristbandTabsProps) {
  const pathname = useLocation({ select: (location) => location.pathname })
  const tab: Tab = pathname.replace(/\/$/, "").endsWith("/data")
    ? "data"
    : "artwork"
  const params = { projectId, wristbandId }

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
          Artwork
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
          Data
        </TabsTrigger>
      </TabsList>
    </Tabs>
  )
}
