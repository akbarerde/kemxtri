import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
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

import { MATERIAL_CATEGORY, useSaveCategory } from "./queries"
import { useT } from "@/lib/i18n"
import { commandErrorMessage } from "@/lib/ipc/errors"
import type { CategoryDto } from "@workspace/api-client"

export function CategoryDialog({
  category,
  parent,
  parentCategories,
  open,
  onClose,
}: {
  category: CategoryDto | null
  parent: string | null
  parentCategories: Array<string>
  open: boolean
  onClose: () => void
}) {
  const save = useSaveCategory()
  const t = useT()

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next && !save.isPending) {
          onClose()
          save.reset()
        }
      }}
    >
      <DialogContent showCloseButton={false}>
        <DialogHeader>
          <DialogTitle>
            {t(
              category
                ? "inventory.editCategory"
                : parent
                  ? "inventory.addSubcategory"
                  : "inventory.addCategory"
            )}
          </DialogTitle>
        </DialogHeader>
        <form
          key={category?.name ?? "new"}
          id="inventory-category-form"
          onSubmit={(event) => {
            event.preventDefault()
            if (save.isPending) return
            const form = new FormData(event.currentTarget)
            save.mutate(
              {
                originalName: category?.name,
                expectedVersion: category?.version ?? null,
                input: {
                  name: String(form.get("name") ?? ""),
                  description: String(form.get("description") ?? ""),
                  parent: parent ? String(form.get("parent") ?? parent) : null,
                },
              },
              { onSuccess: onClose }
            )
          }}
          onChange={() => {
            if (save.error) save.reset()
          }}
        >
          <FieldGroup>
            {parent && (
              <Field>
                <FieldLabel htmlFor="inventory-category-parent">
                  {t("inventory.parentCategory")}
                </FieldLabel>
                <Select
                  name="parent"
                  defaultValue={parent}
                  required
                  disabled={save.isPending}
                  items={parentCategories.map((name) => ({
                    label: name,
                    value: name,
                  }))}
                >
                  <SelectTrigger
                    id="inventory-category-parent"
                    className="w-full"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectGroup>
                      {parentCategories.map((name) => (
                        <SelectItem key={name} value={name}>
                          {name}
                        </SelectItem>
                      ))}
                    </SelectGroup>
                  </SelectContent>
                </Select>
              </Field>
            )}
            <Field>
              <FieldLabel htmlFor="inventory-category-name">
                {t("common.name")}
              </FieldLabel>
              <Input
                id="inventory-category-name"
                name="name"
                required
                defaultValue={category?.name}
                readOnly={
                  save.isPending || category?.name === MATERIAL_CATEGORY
                }
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="inventory-category-description">
                {t("common.description")}
              </FieldLabel>
              <Textarea
                id="inventory-category-description"
                name="description"
                required
                defaultValue={category?.description}
                readOnly={save.isPending}
              />
            </Field>
            {save.error && (
              <FieldError id="inventory-category-error">
                {commandErrorMessage(save.error)}
              </FieldError>
            )}
          </FieldGroup>
        </form>
        <DialogFooter>
          <DialogClose
            render={<Button variant="outline" />}
            disabled={save.isPending}
          >
            {t("common.cancel")}
          </DialogClose>
          <Button
            type="submit"
            form="inventory-category-form"
            disabled={save.isPending}
          >
            {save.isPending && <Spinner data-icon="inline-start" />}
            {t("common.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
