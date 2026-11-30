import type { ComponentProps, ReactElement } from "react"
import { Button } from "@workspace/ui/components/button"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"
import { cn } from "@workspace/ui/lib/utils"

interface HeaderButtonProps extends ComponentProps<typeof Button> {
  /** Accessible name, also shown as the tooltip. */
  label: string
  /**
   * Wraps the button in another trigger, e.g. a menu's:
   * `(button) => <DropdownMenuTrigger render={button} />`.
   */
  wrap?: (button: ReactElement) => ReactElement
}

/** A square icon button for the header, with its label as a tooltip below. */
export function HeaderButton({
  label,
  className,
  wrap,
  children,
  ...props
}: HeaderButtonProps) {
  const button = (
    <Button
      variant="ghost"
      size="icon"
      className={cn("cursor-pointer", className)}
      aria-label={label}
      {...props}
    />
  )

  return (
    <Tooltip>
      <TooltipTrigger render={wrap ? wrap(button) : button}>
        {children}
      </TooltipTrigger>
      <TooltipContent side="bottom">{label}</TooltipContent>
    </Tooltip>
  )
}
