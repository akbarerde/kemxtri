import { IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"

import type { ColumnDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/**
 * What "Add" places: the standard number panel, the standard QR panel
 * (one object with the QR symbol and its UID), or a text.
 */
export type AddChoice = "number" | "qr" | "static"

const CHOICES: Array<{
  value: AddChoice
  labelKey: MessageKey
  hintKey: MessageKey
  /** Created data offers columns of this format; imported data, all. */
  format: ColumnDto["kind"]["kind"]
}> = [
  {
    value: "number",
    labelKey: "data.format.sequential",
    hintKey: "canvas.addNumberHint",
    format: "sequential",
  },
  {
    value: "qr",
    labelKey: "canvas.qrCode",
    hintKey: "canvas.addQrHint",
    format: "uid",
  },
  {
    value: "static",
    labelKey: "data.format.static",
    hintKey: "canvas.addStaticHint",
    format: "static",
  },
]

interface AddElementMenuProps {
  columns: ReadonlyArray<ColumnDto>
  onAdd: (choice: AddChoice, column: string) => void
  disabled?: boolean
}

/**
 * "Add": Sequential Number, QR Code or Static, each from a column of that
 * format (a submenu when there are several).
 */
export function AddElementMenu({
  columns,
  onAdd,
  disabled,
}: AddElementMenuProps) {
  const t = useT()

  return (
    <DropdownMenu>
      <Tooltip>
        <TooltipTrigger
          render={
            <DropdownMenuTrigger
              disabled={disabled}
              render={<Button variant="ghost" size="icon-sm" />}
            />
          }
          aria-label={t("canvas.add")}
        >
          <IconPlus aria-hidden />
        </TooltipTrigger>
        <TooltipContent>{t("canvas.add")}</TooltipContent>
      </Tooltip>
      <DropdownMenuContent align="start" className="w-72">
        <DropdownMenuGroup>
          {CHOICES.map((choice) => {
            const label = t(choice.labelKey)
            const usable = columns.filter(
              (c) => c.kind.kind === choice.format || c.kind.kind === "imported"
            )
            const text = (hint: string) => (
              <span className="flex min-w-0 flex-col">
                <span>{label}</span>
                <span className="text-xs text-muted-foreground">{hint}</span>
              </span>
            )
            if (usable.length === 1) {
              const only = usable[0].name
              return (
                <DropdownMenuItem
                  key={choice.value}
                  onClick={() => onAdd(choice.value, only)}
                >
                  {text(t(choice.hintKey))}
                </DropdownMenuItem>
              )
            }
            if (usable.length === 0) {
              return (
                <DropdownMenuItem key={choice.value} disabled>
                  {text(t("canvas.addNoColumn", { format: label }))}
                </DropdownMenuItem>
              )
            }
            return (
              <DropdownMenuSub key={choice.value}>
                <DropdownMenuSubTrigger>
                  {text(t(choice.hintKey))}
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent className="w-56">
                  <DropdownMenuLabel>
                    {t("canvas.sourceColumn")}
                  </DropdownMenuLabel>
                  {usable.map((column) => (
                    <DropdownMenuItem
                      key={column.name}
                      onClick={() => onAdd(choice.value, column.name)}
                    >
                      <span className="truncate">{column.name}</span>
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            )
          })}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
