import { Link, useLocation } from "@tanstack/react-router"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"

type Step = "settings" | "data" | "artwork"

interface WristbandStepsProps {
  projectId: string
  wristbandId: string
}

/** The wristband's steps as tabs; the active tab follows the URL. */
export function WristbandSteps({
  projectId,
  wristbandId,
}: WristbandStepsProps) {
  const pathname = useLocation({ select: (location) => location.pathname })
  const path = pathname.replace(/\/$/, "")
  const step: Step = path.endsWith("/artwork")
    ? "artwork"
    : path.endsWith("/data")
      ? "data"
      : "settings"
  const params = { projectId, wristbandId }

  return (
    <Tabs value={step}>
      <TabsList>
        <TabsTrigger
          value="settings"
          nativeButton={false}
          render={
            <Link
              to="/projects/$projectId/wristbands/$wristbandId"
              params={params}
            />
          }
        >
          Settings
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
      </TabsList>
    </Tabs>
  )
}
