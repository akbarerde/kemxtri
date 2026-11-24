import type { ProjectDto } from "@/lib/ipc/bindings"

/** "Delete “Fest” and its 2 wristbands? …", for one or more projects. */
export function deleteQuestion(projects: ReadonlyArray<ProjectDto>): string {
  const wristbands = projects.reduce((sum, p) => sum + p.wristbandCount, 0)
  const noun = wristbands === 1 ? "wristband" : "wristbands"
  const what =
    projects.length === 1
      ? `“${projects[0].name}”`
      : `${projects.length} projects`
  const its = projects.length === 1 ? "its" : "their"
  return wristbands === 0
    ? `Delete ${what}? This cannot be undone.`
    : `Delete ${what} and ${its} ${wristbands} ${noun}? This cannot be undone.`
}
