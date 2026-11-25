import { useForm } from "@tanstack/react-form"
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
import { Spinner } from "@workspace/ui/components/spinner"

import { useAddItem, useUpdateItem } from "./queries"
import { boundedText } from "@/features/projects/schemas"
import { SuggestionField } from "@/features/projects/suggestion-field"
import type { ItemDto, ItemInput } from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"
import { translate, useT } from "@/lib/i18n"

const FORM_ID = "inventory-item"
const FIELDS = ["name", "category"]

/** The backend's limits: a name as long as a wristband's material. */
const itemSchema = z.object({
  name: boundedText("common.name", 40, true),
  category: boundedText("inventory.category", 40, true),
})

interface ItemDialogProps {
  /** The item to edit, or `null` to add one. */
  item: ItemDto | null
  open: boolean
  onOpenChange: (open: boolean) => void
  /** Categories in use, offered as suggestions. */
  categories: ReadonlyArray<string>
  /** The category a new item starts with. */
  defaultCategory?: string
}

/** Adds an item, or edits one: its name and category. */
export function ItemDialog({
  item,
  open,
  onOpenChange,
  categories,
  defaultCategory = "",
}: ItemDialogProps) {
  const t = useT()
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
        { id: item.id, input },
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
        {open && (
          <ItemForm
            key={item?.id ?? "new"}
            defaultValues={{
              name: item?.name ?? "",
              category: item?.category ?? defaultCategory,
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
  defaultValues: ItemInput
  categories: ReadonlyArray<string>
  serverError: unknown
  onSubmit: (input: ItemInput) => void
}) {
  const t = useT()
  const form = useForm({
    defaultValues,
    validators: { onChange: itemSchema, onSubmit: itemSchema },
    onSubmit: ({ value }) =>
      onSubmit({ name: value.name.trim(), category: value.category.trim() }),
  })
  const formError =
    serverError &&
    !(
      isCommandError(serverError) &&
      "field" in serverError &&
      FIELDS.includes(serverError.field)
    )
      ? commandErrorMessage(serverError)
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
                <SuggestionField
                  id={`${FORM_ID}-category`}
                  name={field.name}
                  value={field.state.value}
                  invalid={invalid}
                  options={categories}
                  suggestionsLabel={t("wristband.suggestedCategories")}
                  placeholder={t("inventory.categoryPlaceholder")}
                  onChange={field.handleChange}
                  onBlur={field.handleBlur}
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
      </FieldGroup>
    </form>
  )
}
