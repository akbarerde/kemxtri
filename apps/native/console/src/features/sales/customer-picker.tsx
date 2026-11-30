import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconCheck, IconSearch } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@workspace/ui/components/input-group"
import { Spinner } from "@workspace/ui/components/spinner"

import { partnersQuery } from "@/features/partners/queries"
import { useT } from "@/lib/i18n"
import type { CustomerSnapshot } from "@workspace/api-client"
import { commandErrorMessage } from "@/lib/ipc/errors"

export function CustomerPicker({
  selected,
  busy,
  title,
  submitLabel,
  onSelect,
  onClose,
}: {
  selected?: string
  busy: boolean
  title: string
  submitLabel: string
  onSelect: (customer: CustomerSnapshot) => void
  onClose: () => void
}) {
  const t = useT()
  const [filter, setFilter] = useState("")
  const [value, setValue] = useState(selected)
  const query = useQuery(partnersQuery("customer"))
  const customers = (query.data ?? []).filter((customer) => customer.active)
  const customer = customers.find((entry) => entry.id === value)
  const term = filter.trim().toLowerCase()
  const visible = customers.filter(
    ({ code, name }) =>
      code.toLowerCase().includes(term) || name.toLowerCase().includes(term)
  )

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
    >
      <DialogContent showCloseButton={false} className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
        </DialogHeader>
        <InputGroup>
          <InputGroupAddon>
            <IconSearch />
          </InputGroupAddon>
          <InputGroupInput
            aria-label={t("sales.searchCustomers")}
            placeholder={t("sales.searchCustomers")}
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            disabled={busy}
          />
        </InputGroup>
        {query.isPending ? (
          <Spinner aria-label={t("sales.loadingCustomers")} />
        ) : null}
        {query.isError ? (
          <p role="alert" className="text-sm text-destructive">
            {commandErrorMessage(query.error)}
          </p>
        ) : null}
        {!query.isPending && !query.isError && !visible.length && (
          <p className="py-3 text-sm text-muted-foreground">
            {t(
              customers.length
                ? "sales.noCustomerMatch"
                : "sales.noActiveCustomers"
            )}
          </p>
        )}
        {visible.length > 0 && (
          <ul className="flex max-h-[min(18rem,40dvh)] flex-col gap-1 overflow-y-auto">
            {visible.map((entry) => (
              <li key={entry.id}>
                <Button
                  variant={entry.id === value ? "secondary" : "ghost"}
                  className="h-auto min-h-8 w-full justify-start py-1.5 text-left whitespace-normal"
                  aria-pressed={entry.id === value}
                  disabled={busy}
                  onClick={() => setValue(entry.id)}
                >
                  <span className="shrink-0 font-mono text-xs text-muted-foreground">
                    {entry.code}
                  </span>
                  <span className="min-w-0 flex-1 wrap-anywhere">
                    {entry.name}
                  </span>
                  {entry.id === value && <IconCheck data-icon="inline-end" />}
                </Button>
              </li>
            ))}
          </ul>
        )}
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button
            disabled={!customer || busy}
            onClick={() => {
              if (customer) onSelect(customer)
            }}
          >
            {busy && <Spinner data-icon="inline-start" />}
            {submitLabel}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
