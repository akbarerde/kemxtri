/** Projects: the overview, the project page and project files. */
export const projects = {
  "projects.title": "Overview",
  "projects.description":
    "Each project groups the wristbands of one event or client.",
  "projects.new": "New Project",
  "projects.emptyTitle": "No projects yet",
  "projects.emptyDescription":
    "Create a project, then add the wristbands to print for it.",
  "projects.newTitle": "New project",
  "projects.editTitle": "Edit project",
  "projects.dialogDescription":
    "A project groups the wristbands of one event or client.",
  "projects.descriptionPlaceholder":
    "Event, client or notes for the print team",
  "projects.project": "Project",
  "projects.wristbands": "Wristbands",
  "projects.addWristband": "Add wristband",
  "projects.addWristbandEllipsis": "Add wristband…",
  "projects.sort.updated": "Last updated",
  "projects.sort.created": "Newest",
  "projects.sort.oldest": "Oldest",
  "projects.sort.name": "Name (A–Z)",
  "projects.sort.wristbands": "Most wristbands",
  "projects.filter": "Filter projects",
  "projects.filterPlaceholder": "Filter projects…",
  "projects.noMatch": "No projects match the filter.",
  "projects.deleteOne": "Delete project",
  "projects.deleteMany": "Delete projects",
  "projects.deleteManyQuestion":
    "Delete {count} projects? This cannot be undone.",
  "projects.deleteOneWithWristbands": {
    one: "Delete “{name}” and its {count} wristband? This cannot be undone.",
    other: "Delete “{name}” and its {count} wristbands? This cannot be undone.",
  },
  "projects.deleteManyWithWristbands": {
    one: "Delete {projects} projects and their {count} wristband? This cannot be undone.",
    other:
      "Delete {projects} projects and their {count} wristbands? This cannot be undone.",
  },
  "projects.deletedOne": "Project “{name}” deleted",
  "projects.deletedMany": "{count} projects deleted",
  "projects.exported": "Project exported",
  "projects.imported": "Project imported",
  "projects.sharedCodes": {
    one: "{count} code in this project is also used by another project on this PC.",
    other:
      "{count} codes in this project are also used by another project on this PC.",
  },
  "projects.replaceTitle": "Replace {name}?",
  "projects.replaceRenamed":
    "The project on this PC is replaced with “{name}” from the file, including its wristbands, data, canvases and export history.",
  "projects.replaceSame":
    "The project on this PC is replaced with the one in the file, including its wristbands, data, canvases and export history.",
  "projects.replace": "Replace",
  "projects.replacing": "Replacing…",
  "projects.notFound": "Project not found",
  "projects.notFoundDescription":
    "It may have been deleted. Its wristbands were deleted with it.",
  "projects.backToProjects": "Back to projects",
} as const
