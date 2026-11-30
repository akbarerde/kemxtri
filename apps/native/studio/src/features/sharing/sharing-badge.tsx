import { Badge } from "@workspace/ui/components/badge"

import { useT } from "@/lib/i18n"
import type { SharedProjectDto } from "@/lib/ipc/bindings"

/** Who holds a project, or what this PC may do with it. */
export function SharingBadge({ project }: { project: SharedProjectDto }) {
  const t = useT()
  if (project.lock && !project.held) {
    return (
      <Badge variant="secondary" data-testid="sharing-badge">
        {t("sharing.badge.lockedBy", {
          name: project.lock.name,
          device:
            project.lock.deviceName ||
            project.lock.deviceId.slice(0, 8) ||
            t("sharing.badge.unknownDevice"),
        })}
      </Badge>
    )
  }
  if (project.held) {
    return (
      <span className="flex flex-wrap gap-1" data-testid="sharing-badge">
        <Badge>
          {project.latestVersion == null && project.localVersion == null
            ? t("sharing.badge.mine")
            : t("sharing.badge.editingHere")}
        </Badge>
        {project.conflictOf && (
          <Badge variant="outline">{t("sharing.badge.conflictCopy")}</Badge>
        )}
      </span>
    )
  }
  if (!project.local) {
    return (
      <Badge variant="outline" data-testid="sharing-badge">
        {t("sharing.badge.notHere")}
      </Badge>
    )
  }
  return (
    <Badge variant="outline" data-testid="sharing-badge">
      {t("sharing.badge.readOnly")}
    </Badge>
  )
}
