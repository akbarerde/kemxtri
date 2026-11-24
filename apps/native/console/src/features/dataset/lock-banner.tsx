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

import { useUnlockDataset } from "./queries"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

/**
 * Shown on every step of an exported wristband: its codes and print
 * settings are locked so reprints match. Unlock asks first.
 */
export function LockBanner({ wristband }: { wristband: WristbandDto }) {
  const unlock = useUnlockDataset()

  return (
    <Alert>
      <IconLock />
      <AlertTitle>Exported — codes and print settings are locked.</AlertTitle>
      <AlertDescription>
        Reprints stay identical. The quantity can still grow.
      </AlertDescription>
      <AlertAction>
        <AlertDialog>
          <AlertDialogTrigger render={<Button variant="outline" size="sm" />}>
            <IconLockOpen data-icon="inline-start" />
            Unlock
          </AlertDialogTrigger>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>Unlock {wristband.name}?</AlertDialogTitle>
              <AlertDialogDescription>
                Reprints made after changes may no longer match the earlier
                print.
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                disabled={unlock.isPending}
                onClick={() =>
                  unlock.mutate(wristband.id, {
                    onSuccess: () => toast.success("Unlocked"),
                    onError: (error) => toast.error(commandErrorMessage(error)),
                  })
                }
              >
                Unlock
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </AlertAction>
    </Alert>
  )
}
