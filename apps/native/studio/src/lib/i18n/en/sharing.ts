/** Shared projects: who holds a project, read-only views, check-out and check-in. */
export const sharing = {
  "sharing.column": "Sharing",
  "sharing.badge.editingHere": "Editing here",
  "sharing.badge.lockedBy": "Being edited by {name} on {device}",
  "sharing.badge.readOnly": "Read-only",
  "sharing.badge.notHere": "On the server",
  "sharing.badge.mine": "Not checked in yet",
  "sharing.badge.conflictCopy": "Conflict copy",
  "sharing.badge.unknownDevice": "another PC",
  "sharing.readOnlyNotice": "Read-only — check out this project to edit",
  "sharing.editingNotice":
    "You're editing this project. Changes are checked in every 5 minutes while online, and when you press Done editing.",
  "sharing.conflictNotice":
    "This project was kept when its lock was broken meanwhile. Press Done editing to check it in as a project of its own.",
  "sharing.edit": "Edit",
  "sharing.doneEditing": "Done editing",
  "sharing.open": "Open",
  "sharing.opening": "Opening…",
  "sharing.checkoutDone": "Checked out. You can edit this project.",
  "sharing.doneEditingDone":
    "Checked in as version {version}. Others can edit it now.",
  "sharing.conflictCopyMade":
    "This project's lock was broken while you were away. Your changes were kept as “{name}”.",
  "sharing.serverProjects": "Projects on the server",
  "sharing.serverProjectsHint":
    "These projects aren't on this PC yet. Open one to read it, or check it out to edit it.",
  "sharing.offlineList": "Offline — only the projects on this PC are listed.",
  "error.studio.locked": "Being edited by {name} on {device}.",
  "error.studio.notHolder": "This PC doesn't hold this project any more.",
  "error.studio.staleBundle":
    "The project has a newer version on the server. Open it again to see it.",
  "error.studio.noBundle": "This project hasn't been checked in yet.",
  "error.studio.readOnly": "Read-only — check out this project to edit",
  "error.studio.bundleDamaged":
    "The project file arrived damaged. Try the check-in again.",
  "error.studio.uploadCut":
    "The connection dropped while sending the project. Try again.",
  "error.studio.bundleTooLarge": "The project is too big to send.",
} as const
