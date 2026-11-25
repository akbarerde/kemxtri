import type { ProjectDto } from "@/lib/ipc/bindings"
import type { T } from "@/lib/i18n"

/** "Delete “Fest” and its 2 wristbands? …", for one or more projects. */
export function deleteQuestion(
  projects: ReadonlyArray<ProjectDto>,
  t: T
): string {
  const wristbands = projects.reduce((sum, p) => sum + p.wristbandCount, 0)
  if (projects.length === 1) {
    const { name } = projects[0]
    return wristbands === 0
      ? t("common.deleteNamed", { name })
      : t("projects.deleteOneWithWristbands", { name, count: wristbands })
  }
  return wristbands === 0
    ? t("projects.deleteManyQuestion", { count: projects.length })
    : t("projects.deleteManyWithWristbands", {
        projects: projects.length,
        count: wristbands,
      })
}
