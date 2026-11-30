import { useQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { IconCloudDownload } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Spinner } from "@workspace/ui/components/spinner"

import { useT } from "@/lib/i18n"

import { SharingBadge } from "./sharing-badge"
import { sharedProjectsQuery, useOpenShared } from "./queries"

/**
 * The projects of the server this PC doesn't have yet (each with who holds
 * it), and a note when the server can't be reached.
 */
export function ServerProjects() {
  const t = useT()
  const navigate = useNavigate()
  const { data } = useQuery(sharedProjectsQuery)
  const open = useOpenShared()
  if (!data) return null
  const remote = data.projects.filter((project) => !project.local)

  return (
    <section className="flex flex-col gap-3" data-testid="server-projects">
      {!data.online && (
        <p className="text-sm text-muted-foreground">
          {t("sharing.offlineList")}
        </p>
      )}
      {remote.length > 0 && (
        <>
          <div className="flex flex-col gap-1">
            <h2 className="font-heading text-lg font-medium">
              {t("sharing.serverProjects")}
            </h2>
            <p className="text-sm text-muted-foreground">
              {t("sharing.serverProjectsHint")}
            </p>
          </div>
          <ul className="flex flex-col divide-y rounded-lg border">
            {remote.map((project) => (
              <li
                key={project.id}
                data-testid="server-project"
                className="flex items-center justify-between gap-3 px-3 py-2"
              >
                <div className="flex min-w-0 flex-col gap-1">
                  <span className="truncate font-medium">{project.name}</span>
                  <SharingBadge project={project} />
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  data-testid="open-shared"
                  disabled={open.isPending || project.latestVersion == null}
                  onClick={() =>
                    open.mutate(project.id, {
                      onSuccess: () =>
                        void navigate({
                          to: "/projects/$projectId",
                          params: { projectId: project.id },
                        }),
                    })
                  }
                >
                  {open.isPending && open.variables === project.id ? (
                    <Spinner />
                  ) : (
                    <IconCloudDownload />
                  )}
                  {t("sharing.open")}
                </Button>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  )
}
