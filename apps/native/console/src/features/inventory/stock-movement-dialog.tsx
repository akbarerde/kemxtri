import { useId, useRef, useState } from "react"
import type { FormEvent } from "react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import {
  Field,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"

import { useRecordStockMovement } from "./queries"
import { translate, useT } from "@/lib/i18n"
import type { ItemDto, StockDirection } from "@/lib/ipc/bindings"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"

const MAX_QUANTITY = 4_294_967_295
const MAX_NOTE = 160

interface StockMovementDialogProps {
  item: ItemDto
  direction: StockDirection
  onClose: () => void
}

export function StockMovementDialog({
  item,
  direction,
  onClose,
}: StockMovementDialogProps) {
  const t = useT()
  const id = useId()
  const record = useRecordStockMovement()
  const quantityInput = useRef<HTMLInputElement>(null)
  const noteInput = useRef<HTMLInputElement>(null)
  const [inputError, setInputError] = useState<{
    field: "quantity" | "note"
    message: string
  } | null>(null)
  const quantityError =
    inputError?.field === "quantity"
      ? inputError.message
      : fieldError(record.error, "quantity")
  const noteError =
    inputError?.field === "note"
      ? inputError.message
      : fieldError(record.error, "note")
  const formError =
    record.error && !quantityError && !noteError
      ? commandErrorMessage(record.error)
      : undefined

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (record.isPending) return

    const fields = new FormData(event.currentTarget)
    const rawQuantity = String(fields.get("quantity") ?? "").trim()
    const quantity = Number(rawQuantity)
    const note = String(fields.get("note") ?? "").trim()
    if (!/^\d+$/.test(rawQuantity) || quantity < 1 || quantity > MAX_QUANTITY) {
      setInputError({
        field: "quantity",
        message: t("inventory.quantityRange", { max: MAX_QUANTITY }),
      })
      quantityInput.current?.focus()
      return
    }
    if ([...note].length > MAX_NOTE) {
      setInputError({
        field: "note",
        message: t("form.tooLong", {
          field: t("inventory.note"),
          max: MAX_NOTE,
        }),
      })
      noteInput.current?.focus()
      return
    }

    record.mutate(
      { id: item.id, input: { direction, quantity, note } },
      {
        onSuccess: () => {
          toast.success(translate("inventory.movementSaved"))
          onClose()
        },
      }
    )
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !record.isPending && onClose()}
    >
      <DialogContent initialFocus={quantityInput} showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>
            {t(direction === "in" ? "inventory.stockIn" : "inventory.stockOut")}
          </DialogTitle>
          <DialogDescription>
            {t("inventory.currentStock", {
              name: item.name,
              category: item.category,
              count: item.stockOnHand,
            })}
          </DialogDescription>
        </DialogHeader>
        <form
          id={id}
          noValidate
          onSubmit={submit}
          onChange={() => {
            if (inputError) setInputError(null)
            if (record.error) record.reset()
          }}
        >
          <FieldGroup>
            <Field data-invalid={!!quantityError}>
              <FieldLabel htmlFor={`${id}-quantity`}>
                {t("inventory.quantity")}
              </FieldLabel>
              <Input
                ref={quantityInput}
                id={`${id}-quantity`}
                name="quantity"
                inputMode="numeric"
                autoComplete="off"
                required
                readOnly={record.isPending}
                aria-invalid={!!quantityError}
                aria-describedby={
                  quantityError ? `${id}-quantity-error` : undefined
                }
              />
              {quantityError && (
                <FieldError id={`${id}-quantity-error`}>
                  {quantityError}
                </FieldError>
              )}
            </Field>
            <Field data-invalid={!!noteError}>
              <FieldLabel htmlFor={`${id}-note`}>
                {t("inventory.optionalNote")}
              </FieldLabel>
              <Input
                ref={noteInput}
                id={`${id}-note`}
                name="note"
                readOnly={record.isPending}
                aria-invalid={!!noteError}
                aria-describedby={noteError ? `${id}-note-error` : undefined}
              />
              {noteError && (
                <FieldError id={`${id}-note-error`}>{noteError}</FieldError>
              )}
            </Field>
            {formError && <FieldError>{formError}</FieldError>}
          </FieldGroup>
        </form>
        <DialogFooter>
          <DialogClose
            disabled={record.isPending}
            render={<Button variant="outline" />}
          >
            {t("common.cancel")}
          </DialogClose>
          <Button type="submit" form={id} disabled={record.isPending}>
            {record.isPending && <Spinner data-icon="inline-start" />}
            {t("common.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
