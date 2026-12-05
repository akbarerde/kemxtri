import { useForm } from "@tanstack/react-form"
import { useQuery } from "@tanstack/react-query"
import { toast } from "sonner"
import { z } from "zod"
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
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Spinner } from "@workspace/ui/components/spinner"
import { Textarea } from "@workspace/ui/components/textarea"

import { inputNumber, parseNumber } from "./format"
import {
  UOM_OPTIONS,
  nextItemCodeQuery,
  uomItems,
  useAddItem,
  useUpdateItem,
} from "./queries"
import { numberText } from "./schemas"
import { boundedText } from "@/lib/bounded-text"
import type { ItemDto } from "@workspace/api-client"
import type { ItemInput } from "@workspace/core-api-client"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"

const FORM_ID = "inventory-item"
const FIELDS = ["code", "name", "category", "uom", "specifications", "minStock"]

/** The backend's limits: a name as long as a wristband's material. */
const itemSchema = z.object({
  code: boundedText("inventory.code", 20, true),
  name: boundedText("common.name", 40, true),
  category: boundedText("inventory.category", 40, true),
  uom: boundedText("inventory.uom", 16, true),
  specifications: boundedText("inventory.specifications", 240, false),
  minStock: numberText("inventory.minStock"),
})

/** The form's values: numbers stay text while typing. */
type ItemValues = Omit<ItemInput, "minStock"> & { minStock: string }

interface ItemDialogProps {
  /** The item to edit, or `null` to add one. */
  item: ItemDto | null
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Categories configured in Inventory. */
  categories: ReadonlyArray<string>
}

/** Adds an item (with the next free code proposed), or edits one. */
export function ItemDialog({
  item,
  open,
  onOpenChange,
  categories,
}: ItemDialogProps) {
  const t = useT()
  const nextCode = useQuery({ ...nextItemCodeQuery, enabled: open && !item })
  const add = useAddItem()
  const update = useUpdateItem()
  const mutation = item ? update : add
  const close = (next: boolean) => {
    onOpenChange(next)
    if (!next) {
      add.reset()
      update.reset()
    }
  }
  const submit = (input: ItemInput) => {
    if (item) {
      update.mutate(
        { id: item.id, input: { ...input, expectedVersion: item.version } },
        {
          onSuccess: () => {
            toast.success(translate("common.saved"))
            close(false)
          },
        }
      )
    } else {
      add.mutate(input, {
        onSuccess: () => {
          toast.success(translate("inventory.added"))
          close(false)
        },
      })
    }
  }

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {item ? t("inventory.editTitle") : t("inventory.addTitle")}
          </DialogTitle>
          <DialogDescription>
            {t("inventory.dialogDescription")}
          </DialogDescription>
        </DialogHeader>
        {open && (item || nextCode.isFetched) && (
          <ItemForm
            key={item?.id ?? "new"}
            defaultValues={{
              code: item?.code ?? nextCode.data ?? "",
              minStock: inputNumber(item?.minStock ?? 0, t),
              name: item?.name ?? "",
              uom: item?.uom ?? "pcs",
              specifications: item?.specifications ?? "",
              category: item
                ? (categories.find(
                    (category) =>
                      category.toLowerCase() === item.category.toLowerCase()
                  ) ?? "")
                : "",
            }}
            categories={categories}
            serverError={mutation.error}
            onSubmit={submit}
          />
        )}
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            {t("common.cancel")}
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={mutation.isPending}>
            {mutation.isPending && <Spinner data-icon="inline-start" />}
            {item ? t("common.save") : t("inventory.addItem")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

function ItemForm({
  defaultValues,
  categories,
  serverError,
  onSubmit,
}: {
  defaultValues: ItemValues
  categories: ReadonlyArray<string>
  serverError: unknown
  onSubmit: (input: ItemInput) => void
}) {
  const t = useT()
  const form = useForm({
    defaultValues,
    validators: { onChange: itemSchema, onSubmit: itemSchema },
    onSubmit: ({ value }) =>
      onSubmit({
        code: value.code.trim(),
        minStock: parseNumber(value.minStock, t, true) ?? 0,
        name: value.name.trim(),
        category: value.category.trim(),
        uom: value.uom.trim(),
        specifications: value.specifications.trim(),
      }),
  })
  const formError =
    serverError &&
    !(
      isCommandError(serverError) &&
      (serverError.kind === "Validation" || serverError.kind === "Conflict") &&
      FIELDS.includes(serverError.field)
    )
      ? commandErrorMessage(serverError)
      : undefined
  const requestId =
    isCommandError(serverError) &&
    "requestId" in serverError &&
    typeof serverError.requestId === "string"
      ? serverError.requestId
      : undefined

  return (
    <form
      id={FORM_ID}
      noValidate
      onSubmit={(event) => {
        event.preventDefault()
        void form.handleSubmit()
      }}
    >
      <FieldGroup>
        <form.Field name="code">
          {(field) => {
            const server = fieldError(serverError, "code")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-code`}>
                  {t("inventory.code")}
                </FieldLabel>
                <Input
                  id={`${FORM_ID}-code`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  autoComplete="off"
                  className="font-mono"
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        <form.Field name="name">
          {(field) => {
            const server = fieldError(serverError, "name")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-name`}>
                  {t("common.name")}
                </FieldLabel>
                <Input
                  id={`${FORM_ID}-name`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  autoComplete="off"
                  autoFocus
                  placeholder={t("inventory.namePlaceholder")}
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        <form.Field name="category">
          {(field) => {
            const server = fieldError(serverError, "category")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-category`}>
                  {t("inventory.category")}
                </FieldLabel>
                <Select
                  value={field.state.value || null}
                  onValueChange={(value) => field.handleChange(value ?? "")}
                  items={categories.map((category) => ({
                    label: category,
                    value: category,
                  }))}
                >
                  <SelectTrigger
                    id={`${FORM_ID}-category`}
                    className="w-full"
                    aria-invalid={invalid}
                    onBlur={field.handleBlur}
                  >
                    <SelectValue placeholder={t("inventory.chooseCategory")} />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {categories.map((category) => (
                        <SelectItem key={category} value={category}>
                          {category}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        <form.Field name="uom">
          {(field) => {
            const server = fieldError(serverError, "uom")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-uom`}>
                  {t("inventory.uom")}
                </FieldLabel>
                <Select
                  value={field.state.value}
                  onValueChange={(value) => {
                    if (value !== null) field.handleChange(value)
                  }}
                  items={uomItems(defaultValues.uom)}
                >
                  <SelectTrigger
                    id={`${FORM_ID}-uom`}
                    className="w-full"
                    aria-invalid={invalid}
                    onBlur={field.handleBlur}
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {UOM_OPTIONS.map(({ label, value }) => (
                        <SelectItem key={value} value={value}>
                          {label}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        <form.Field name="minStock">
          {(field) => {
            const server = fieldError(serverError, "minStock")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-min-stock`}>
                  {t("inventory.optionalMinStock")}
                </FieldLabel>
                <Input
                  id={`${FORM_ID}-min-stock`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  inputMode="decimal"
                  autoComplete="off"
                  placeholder="0"
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        <form.Field name="specifications">
          {(field) => {
            const server = fieldError(serverError, "specifications")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${FORM_ID}-specifications`}>
                  {t("inventory.optionalSpecifications")}
                </FieldLabel>
                <Textarea
                  id={`${FORM_ID}-specifications`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  placeholder={t("inventory.specificationsPlaceholder")}
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>
        {formError && <FieldError>{formError}</FieldError>}
        {requestId && (
          <p role="status" className="text-xs break-all text-muted-foreground">
            {t("inventory.requestReference", { id: requestId })}
          </p>
        )}
      </FieldGroup>
    </form>
  )
}
