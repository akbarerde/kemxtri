import { createFileRoute, redirect } from "@tanstack/react-router"

/** A wristband opens on its Artwork tab. */
export const Route = createFileRoute(
  "/projects/$projectId/wristbands/$wristbandId/"
)({
  beforeLoad: ({ params }) => {
    throw redirect({
      to: "/projects/$projectId/wristbands/$wristbandId/artwork",
      params,
      replace: true,
    })
  },
})
