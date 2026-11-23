import { Link, useLocation } from "@tanstack/react-router"
import { Tabs, TabsList, TabsTrigger } from "@workspace/ui/components/tabs"

type Step = "settings" | "artwork"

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
  const step: Step = pathname.replace(/\/$/, "").endsWith("/artwork")
    ? "artwork"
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
