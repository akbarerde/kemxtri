/**
 * A save that lost to another user's (error `error.conflict`) shows one
 * message with a Reload button. Reload refetches everything and starts the
 * page over, so forms show the other user's version.
 */
import { toast } from "sonner"

import { translate } from "@/lib/i18n"
import { commandErrorMessage, isConflict } from "@/lib/ipc/errors"

export const CONFLICT_TOAST = "server-conflict"

let reload: () => void = () => {}

/** The root layout registers what Reload does. */
export function setReloadHandler(handler: () => void) {
  reload = handler
}

export function showConflict(message: string) {
  toast.error(message, {
    id: CONFLICT_TOAST,
    duration: Infinity,
    action: {
      label: translate("conflict.reload"),
      onClick: () => {
        toast.dismiss(CONFLICT_TOAST)
        reload()
      },
    },
  })
}

/** An error toast; a conflict also gets the Reload button. */
export function toastError(error: unknown) {
  if (isConflict(error)) showConflict(commandErrorMessage(error))
  else toast.error(commandErrorMessage(error))
}
