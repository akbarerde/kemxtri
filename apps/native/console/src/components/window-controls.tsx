import { useEffect, useState } from "react"
import { IconMinus, IconSquare, IconSquares, IconX } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"

import { commandErrorMessage } from "@/lib/ipc/errors"
import {
  closeWindow,
  isWindowMaximized,
  minimizeWindow,
  onWindowResized,
  toggleMaximizeWindow,
} from "@/lib/ipc/window"

/** Whether the window is maximized, kept in sync with resizes. */
function useWindowMaximized() {
  const [maximized, setMaximized] = useState(false)

  useEffect(() => {
    let stop: (() => void) | undefined
    let disposed = false
    const sync = () => {
      isWindowMaximized()
        .then((value) => {
          if (!disposed) setMaximized(value)
        })
        .catch(() => {})
    }
    sync()
    onWindowResized(sync)
      .then((unlisten) => {
        if (disposed) unlisten()
        else stop = unlisten
      })
      .catch(() => {})
    return () => {
      disposed = true
      stop?.()
    }
  }, [])

  return maximized
}

const run = (action: () => Promise<void>) => () => {
  action().catch((error: unknown) => toast.error(commandErrorMessage(error)))
}

/** Square minimize, maximize/restore and close buttons for the header. */
export function WindowControls({ className }: { className?: string }) {
  const maximized = useWindowMaximized()
  const buttonClass = "cursor-pointer"

  return (
    <div
      data-slot="window-controls"
      className={cn("flex items-center gap-1", className)}
    >
      <Button
        variant="ghost"
        size="icon"
        className={buttonClass}
        aria-label="Minimize"
        title="Minimize"
        onClick={run(minimizeWindow)}
      >
        <IconMinus />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className={buttonClass}
        aria-label={maximized ? "Restore" : "Maximize"}
        title={maximized ? "Restore" : "Maximize"}
        onClick={run(toggleMaximizeWindow)}
      >
        {maximized ? (
          <IconSquares className="size-3.5" />
        ) : (
          <IconSquare className="size-3.5" />
        )}
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className={cn(
          buttonClass,
          "hover:bg-destructive hover:text-white dark:hover:bg-destructive"
        )}
        aria-label="Close"
        title="Close"
        onClick={run(closeWindow)}
      >
        <IconX />
      </Button>
    </div>
  )
}
