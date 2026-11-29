import { useId, useRef, useState } from "react"
import type { ReactNode } from "react"
import { IconSearch } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@workspace/ui/components/dialog"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { useT } from "@/lib/i18n"

interface RecordOption {
  id: string
  name: string
  code: string
  uom?: string
}

export function RecordPicker<T extends RecordOption>({
  id,
  label,
  searchLabel,
  emptyLabel,
  records,
  selected,
  onPick,
  trigger,
  unavailable,
  loading,
  disabled,
  error,
}: {
  id?: string
  label: string
  searchLabel: string
  emptyLabel: string
  records: Array<T>
  selected?: string
  onPick: (record: T) => void
  trigger: ReactNode
  unavailable?: ReactNode
  loading?: boolean
  disabled?: boolean
  error?: string
}) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const [filter, setFilter] = useState("")
  const search = useRef<HTMLInputElement>(null)
  const titleId = useId()
  const needle = filter.trim().toLowerCase()
  const options = records.filter((record) =>
    (record.code + " " + record.name).toLowerCase().includes(needle)
  )

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (next) setFilter("")
      }}
    >
      <DialogTrigger
        render={
          <Button
            id={id}
            type="button"
            variant="outline"
            className="max-w-full min-w-0 justify-start"
          />
        }
        disabled={disabled}
      >
        {trigger}
      </DialogTrigger>
      <DialogContent initialFocus={search}>
        <DialogHeader>
          <DialogTitle id={titleId}>{label}</DialogTitle>
        </DialogHeader>
        <InputGroup>
          <InputGroupAddon>
            <IconSearch />
          </InputGroupAddon>
          <InputGroupInput
            ref={search}
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            aria-label={searchLabel}
            placeholder={searchLabel}
          />
        </InputGroup>
        {loading ? (
          <Spinner role="status" aria-label={searchLabel} />
        ) : error ? (
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        ) : options.length ? (
          <ul
            aria-labelledby={titleId}
            className="flex max-h-[55vh] min-h-0 flex-col gap-1 overflow-auto"
          >
            {options.map((record) => (
              <li key={record.id}>
                <Button
                  type="button"
                  variant={selected === record.id ? "secondary" : "ghost"}
                  className="h-auto min-h-10 w-full justify-between gap-3 px-2 py-2 text-left whitespace-normal"
                  onClick={() => {
                    onPick(record)
                    setOpen(false)
                  }}
                >
                  <span className="min-w-0 wrap-break-word">
                    <span className="font-mono text-muted-foreground">
                      {record.code}
                    </span>
                    {" · "}
                    {record.name}
                  </span>
                  {record.uom && (
                    <span
                      className="shrink-0 text-muted-foreground"
                      title={t("inventory.uom")}
                    >
                      {record.uom}
                    </span>
                  )}
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          <div className="flex flex-col items-start gap-2">
            <p className="text-sm text-muted-foreground">{emptyLabel}</p>
            {!records.length && unavailable}
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}
