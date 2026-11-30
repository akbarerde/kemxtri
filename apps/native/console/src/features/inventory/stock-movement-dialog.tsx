import { useId, useRef, useState } from "react"
import type { FormEvent, RefObject } from "react"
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

import { allowsDecimals, formatMoney, formatQty, parseNumber } from "./format"
import { useRecordStockMovement } from "./queries"
import { translate, useT } from "@/lib/i18n"
import type { ItemDto, StockDirection } from "@workspace/api-client"
import { commandErrorMessage, fieldError } from "@/lib/ipc/errors"

const MAX_QUANTITY = 4_294_967_295
const MAX_NOTE = 160
const MAX_REFERENCE = 60

type FieldName = "quantity" | "unitCost" | "reference" | "note"

interface StockMovementDialogProps {
  item: ItemDto
  direction: StockDirection
  onClose: () => void
}

/**
 * Stock in (quantity at a unit cost) or Stock out (quantity), each with an
 * optional reference (a supplier invoice number) and note.
 */
export function StockMovementDialog({
  item,
  direction,
  onClose,
}: StockMovementDialogProps) {
  const t = useT()
  const id = useId()
  const record = useRecordStockMovement()
  const inputs: Record<FieldName, RefObject<HTMLInputElement | null>> = {
    quantity: useRef<HTMLInputElement>(null),
    unitCost: useRef<HTMLInputElement>(null),
    reference: useRef<HTMLInputElement>(null),
    note: useRef<HTMLInputElement>(null),
  }
  const [inputError, setInputError] = useState<{
    field: FieldName
    message: string
  } | null>(null)
  const errorOf = (field: FieldName) =>
    inputError?.field === field
      ? inputError.message
      : fieldError(record.error, field)
  const fields: Array<FieldName> =
    direction === "in"
      ? ["quantity", "unitCost", "reference", "note"]
      : ["quantity", "reference", "note"]
  const formError =
    record.error && !fields.some((field) => errorOf(field))
      ? commandErrorMessage(record.error)
      : undefined

  function fail(field: FieldName, message: string) {
    setInputError({ field, message })
    inputs[field].current?.focus()
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (record.isPending) return

    const data = new FormData(event.currentTarget)
    const text = (name: FieldName) => String(data.get(name) ?? "").trim()
    const quantity = parseNumber(text("quantity"), t)
    const decimals = allowsDecimals(item.uom)
    if (
      quantity === null ||
      quantity <= 0 ||
      quantity > MAX_QUANTITY ||
      (!decimals && !Number.isInteger(quantity))
    ) {
      fail(
        "quantity",
        t(decimals ? "inventory.quantityDecimal" : "inventory.quantityRange", {
          max: MAX_QUANTITY,
        })
      )
      return
    }
    const unitCost = direction === "in" ? parseNumber(text("unitCost"), t) : 0
    if (unitCost === null) {
      fail(
        "unitCost",
        text("unitCost") === ""
          ? t("form.required", { field: t("inventory.unitCost") })
          : t("inventory.numberInvalid", { field: t("inventory.unitCost") })
      )
      return
    }
    for (const [field, max, label] of [
      ["reference", MAX_REFERENCE, "inventory.reference"],
      ["note", MAX_NOTE, "inventory.note"],
    ] as const) {
      if ([...text(field)].length > max) {
        fail(field, t("form.tooLong", { field: t(label), max }))
        return
      }
    }

    record.mutate(
      {
        id: item.id,
        input: {
          direction,
          quantity,
          unitCost,
          reference: text("reference"),
          note: text("note"),
        },
      },
      {
        onSuccess: () => {
          toast.success(translate("inventory.movementSaved"))
          onClose()
        },
      }
    )
  }

  const field = (
    name: FieldName,
    label: string,
    props: React.ComponentProps<typeof Input> = {}
  ) => {
    const error = errorOf(name)
    return (
      <Field data-invalid={!!error}>
        <FieldLabel htmlFor={`${id}-${name}`}>{label}</FieldLabel>
        <Input
          ref={inputs[name]}
          id={`${id}-${name}`}
          name={name}
          autoComplete="off"
          readOnly={record.isPending}
          aria-invalid={!!error}
          aria-describedby={error ? `${id}-${name}-error` : undefined}
          {...props}
        />
        {error && <FieldError id={`${id}-${name}-error`}>{error}</FieldError>}
      </Field>
    )
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !record.isPending && onClose()}
    >
      <DialogContent initialFocus={inputs.quantity} showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>
            {t(direction === "in" ? "inventory.stockIn" : "inventory.stockOut")}
          </DialogTitle>
          <DialogDescription>
            {t("inventory.currentStockValue", {
              code: item.code,
              name: item.name,
              onHand: formatQty(item.onHand, t),
              uom: item.uom,
              avgCost: formatMoney(item.avgCost, t),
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
            {field("quantity", `${t("inventory.quantity")} (${item.uom})`, {
              inputMode: allowsDecimals(item.uom) ? "decimal" : "numeric",
              required: true,
            })}
            {direction === "in" &&
              field("unitCost", t("inventory.unitCostRp"), {
                inputMode: "decimal",
                required: true,
                placeholder: "0",
              })}
            {field("reference", t("inventory.optionalReference"), {
              placeholder: t("inventory.referencePlaceholder"),
            })}
            {field("note", t("inventory.optionalNote"))}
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
