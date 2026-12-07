import { ActivityRequestError } from "@/lib/activities"
import type { MessageKey } from "@/lib/i18n/en"

const coreKeys: Record<string, MessageKey> = {
  "error.activities.stale": "activities.error.stale",
  "error.activities.invalidText": "activities.error.invalidText",
  "error.activities.tooManyTickets": "activities.error.tooManyTickets",
  "error.activities.invalidTicket": "activities.error.invalidTicket",
  "error.activities.notDraft": "activities.error.notDraft",
  "error.activities.notPublished": "activities.error.notPublished",
  "error.activities.approvalRequired": "activities.error.approvalRequired",
  "error.activities.nameRequired": "activities.error.nameRequired",
  "error.activities.scheduleRequired": "activities.error.scheduleRequired",
  "error.activities.timeZone": "activities.error.timeZone",
  "error.activities.localTime": "activities.error.localTime",
  "error.activities.endBeforeStart": "activities.error.endBeforeStart",
  "error.activities.mediaUnsupported": "activities.error.mediaUnsupported",
  "error.activities.limit": "activities.error.limit",
  "error.activities.invalidRequest": "activities.error.invalidRequest",
  "error.auth.forbidden": "activities.error.forbidden",
}

/** The message for a failed Activity request. Anything unknown stays generic. */
export function activityErrorKey(error: unknown): MessageKey {
  if (error instanceof ActivityRequestError) {
    const known = error.key ? coreKeys[error.key] : undefined
    if (known) return known
    if (error.status === 403) return "activities.error.forbidden"
    if (error.status === 415 || error.status === 413) {
      return "activities.error.mediaUnsupported"
    }
  }
  return "activities.error.generic"
}
