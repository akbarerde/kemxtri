import { IconPlus } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@workspace/ui/components/dropdown-menu"

import { FORMAT_LABEL_KEYS } from "@/features/dataset/column-format"
import type { ColumnDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/** What "Add" can place. */
export type AddChoice = "text" | "qr" | "qrPanel" | "numberPanel"

const CHOICES: Array<{
  value: AddChoice
  labelKey: MessageKey
  /** Columns of this format are listed first. */
  prefer: ColumnDto["kind"]["kind"] | null
}> = [
  { value: "text", labelKey: "canvas.text", prefer: null },
  { value: "qr", labelKey: "canvas.qrCode", prefer: "uid" },
  { value: "qrPanel", labelKey: "canvas.qrPanel", prefer: "uid" },
  {
    value: "numberPanel",
    labelKey: "canvas.numberPanel",
    prefer: "sequential",
  },
]

interface AddElementMenuProps {
  columns: ReadonlyArray<ColumnDto>
  onAdd: (choice: AddChoice, column: string) => void
  disabled?: boolean
}

/** "Add": a mode or a preset, then its source column. */
export function AddElementMenu({
  columns,
  onAdd,
  disabled,
}: AddElementMenuProps) {
  const t = useT()

  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button size="sm" disabled={disabled} />}>
        <IconPlus data-icon="inline-start" />
        {t("canvas.add")}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-56">
        {CHOICES.map((choice, i) => {
          const ordered = [
            ...columns.filter((c) => c.kind.kind === choice.prefer),
            ...columns.filter((c) => c.kind.kind !== choice.prefer),
          ]
          return (
            <DropdownMenuGroup key={choice.value}>
              {i === 2 && <DropdownMenuSeparator />}
              <DropdownMenuSub>
                <DropdownMenuSubTrigger>
                  {t(choice.labelKey)}
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent className="w-56">
                  <DropdownMenuLabel>
                    {t("canvas.sourceColumn")}
                  </DropdownMenuLabel>
                  {ordered.map((column) => (
                    <DropdownMenuItem
                      key={column.name}
                      onClick={() => onAdd(choice.value, column.name)}
                    >
                      <span className="truncate">{column.name}</span>
                      {column.kind.kind !== "imported" && (
                        <span className="ml-auto text-xs text-muted-foreground">
                          {t(FORMAT_LABEL_KEYS[column.kind.kind])}
                        </span>
                      )}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            </DropdownMenuGroup>
          )
        })}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
