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

import { useUnlockData } from "./queries"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

/**
 * Shown on every tab of an exported wristband: its data and print
 * settings are locked so reprints match. Unlock asks first.
 */
export function LockBanner({ wristband }: { wristband: WristbandDto }) {
  const unlock = useUnlockData()
  const t = useT()

  return (
    <Alert>
      <IconLock />
      <AlertTitle>{t("data.locked.title")}</AlertTitle>
      <AlertDescription>{t("data.locked.description")}</AlertDescription>
      <AlertAction>
        <AlertDialog>
          <AlertDialogTrigger render={<Button variant="outline" size="sm" />}>
            <IconLockOpen data-icon="inline-start" />
            {t("data.unlock")}
          </AlertDialogTrigger>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>
                {t("data.unlockTitle", { name: wristband.name })}
              </AlertDialogTitle>
              <AlertDialogDescription>
                {t("data.unlockDescription")}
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
      </AlertAction>
    </Alert>
  )
}
