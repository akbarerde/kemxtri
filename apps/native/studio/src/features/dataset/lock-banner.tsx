import { IconLock, IconLockOpen } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertAction,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import { useUnlockData } from "./queries"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

/**
 * Shown on every tab of an exported wristband: its data and print
 * settings are locked so reprints match. Unlock asks first.
 */
export function LockBanner({ wristband }: { wristband: WristbandDto }) {
  const t = useT()
  const exported = wristband.status === "exported"

  return (
    <Alert>
      <IconLock />
      <AlertTitle>
        {t(exported ? "data.locked.title" : "data.manuallyLocked")}
      </AlertTitle>
      {exported && (
        <AlertDescription>{t("data.locked.description")}</AlertDescription>
      )}
      <AlertAction>
        <UnlockDataButton wristband={wristband} />
      </AlertAction>
    </Alert>
  )
}

export function UnlockDataButton({
  wristband,
  iconOnly = false,
}: {
  wristband: WristbandDto
  iconOnly?: boolean
}) {
  const unlock = useUnlockData()
  const t = useT()
  const label = t("data.unlock")
  const trigger = (
    <AlertDialogTrigger
      render={<Button variant="outline" size={iconOnly ? "icon-sm" : "sm"} />}
      aria-label={label}
      disabled={unlock.isPending}
    >
      {/* Icon only, it shows the state like the Lock button; with a label, the action. */}
      {iconOnly ? (
        <IconLock aria-hidden />
      ) : (
        <IconLockOpen aria-hidden data-icon="inline-start" />
      )}
      {!iconOnly && label}
    </AlertDialogTrigger>
  )
  return (
    <AlertDialog>
      {iconOnly ? (
        <Tooltip>
          <TooltipTrigger render={trigger} />
          <TooltipContent>{label}</TooltipContent>
        </Tooltip>
      ) : (
        trigger
      )}
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {t("data.unlockTitle", { name: wristband.name })}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {t(
              wristband.status === "exported"
                ? "data.unlockDescription"
                : "data.unlockManualDescription"
            )}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            disabled={unlock.isPending}
            onClick={() =>
              unlock.mutate(wristband.id, {
                onSuccess: () => toast.success(t("data.unlocked")),
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            {t("data.unlock")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
