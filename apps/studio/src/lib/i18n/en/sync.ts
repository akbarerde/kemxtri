/** Studio's link to the server: the footer's sync status. */
export const sync = {
  "sync.online": "Online",
  "sync.offline": "Offline",
  "sync.checking": "Checking the server…",
  "sync.signedOut": "Signed out",
  "sync.menu": "Server status",
  "sync.offlineHint":
    "Studio keeps working. What changed is sent when the server is back.",
  "sync.allSent": "Everything is sent.",
  "sync.pending": {
    one: "{count} item waiting to be sent",
    other: "{count} items waiting to be sent",
  },
  "sync.failedTitle": "The server refused",
  "sync.failedHint":
    "These items were not accepted. Retry sends one again; Discard drops it.",
  "sync.lastSync": "Last sent {time}",
  "sync.retry": "Retry",
  "sync.discard": "Discard",
  "sync.now": "Sync now",
  "sync.kind.projectFacts": "Project details",
  "sync.kind.wristbandFacts": "Wristband details",
  "sync.kind.deleteFacts": "Deletion",
  "sync.kind.productionReturn": "Sheets returned",
  "sync.kind.productionEvent": "Printed sheets",
} as const
