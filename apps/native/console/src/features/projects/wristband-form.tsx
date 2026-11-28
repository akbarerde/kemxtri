import { useQuery } from "@tanstack/react-query"
import { useForm } from "@tanstack/react-form"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Link } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import { Input } from "@workspace/ui/components/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Textarea } from "@workspace/ui/components/textarea"

import { parseQuantity } from "./quantity"
import { categoriesQuery } from "./queries"
import {
  quantityErrorMessage,
  toWristbandInput,
  wristbandFormSchema,
} from "./schemas"
import type { WristbandFormValues } from "./schemas"
import { SuggestionField } from "./suggestion-field"
import {
  MATERIAL_CATEGORY,
  inventoryCategoriesQuery,
  inventoryQuery,
} from "@/features/inventory/queries"
import type { SecurityCutDto, WristbandInput } from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"
import type { T } from "@/lib/i18n"

const SERVER_FIELDS = [
  "name",
  "description",
  "category",
  "material",
  "quantity",
]

interface WristbandFormProps {
  /** The `<form>` id, so submit buttons can live outside it (dialog footer). */
  id: string
  defaultValues: WristbandFormValues
  /** Kept as is: the security cut is chosen on the Artwork tab. */
  securityCut: SecurityCutDto
  onSubmit: (input: WristbandInput) => void
  /** The last mutation error; field errors show under their field. */
  serverError?: unknown
  /** Imported data sets the quantity, so it is read-only here. */
  quantityFollowsData?: boolean
}

/** Name, description, category, material and quantity of a wristband. */
/**
 * The typed quantity with the language's thousands separators, as it is
 * typed: "10000" becomes "10.000" (or "10,000"). Only digits count; seven
 * are kept, enough for the range message to show.
 */
function groupDigits(text: string, t: T): string {
  const digits = text.replace(/\D/g, "").slice(0, 7)
  return digits === "" ? "" : t.count(Number(digits))
}

export function WristbandForm({
  id,
  defaultValues,
  securityCut,
  onSubmit,
  serverError,
  quantityFollowsData = false,
}: WristbandFormProps) {
  const t = useT()
  const { data: categories = [] } = useQuery(categoriesQuery)
  const { data: items = [] } = useQuery(inventoryQuery)
  // The Material category of the inventory, in its order.
  const { data: inventoryCategories = [] } = useQuery(inventoryCategoriesQuery)
  const materialKeys = new Set([
    MATERIAL_CATEGORY.toLowerCase(),
    ...inventoryCategories
      .filter((category) => category.parent === MATERIAL_CATEGORY)
      .map((category) => category.name.toLowerCase()),
  ])
  const materials = items
    .filter((item) => materialKeys.has(item.category.toLowerCase()))
    .map((item) => item.name)
  const form = useForm({
    defaultValues,
    validators: {
      onChange: wristbandFormSchema,
      onSubmit: wristbandFormSchema,
    },
    onSubmit: ({ value }) => onSubmit(toWristbandInput(value, securityCut)),
  })

  const formError =
    serverError !== null &&
    serverError !== undefined &&
    !(
      isCommandError(serverError) &&
      "field" in serverError &&
      SERVER_FIELDS.includes(serverError.field)
    )
      ? commandErrorMessage(serverError)
      : undefined

  return (
    <form
      id={id}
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
                <FieldLabel htmlFor={`${id}-name`}>
                  {t("common.name")}
                </FieldLabel>
                <Input
                  id={`${id}-name`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  autoComplete="off"
                  placeholder={t("wristband.namePlaceholder")}
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>

        <form.Field name="description">
          {(field) => {
            const server = fieldError(serverError, "description")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${id}-description`}>
                  {t("common.description")}
                </FieldLabel>
                <Textarea
                  id={`${id}-description`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  rows={2}
                  placeholder={t("wristband.descriptionPlaceholder")}
                />
                {field.state.meta.isTouched && (
                  <FieldError errors={field.state.meta.errors} />
                )}
                {server && <FieldError>{server}</FieldError>}
              </Field>
            )
          }}
        </form.Field>

        <div className="grid gap-6 sm:grid-cols-2">
          <form.Field name="category">
            {(field) => {
              const server = fieldError(serverError, "category")
              const invalid =
                (field.state.meta.isTouched && !field.state.meta.isValid) ||
                !!server
              return (
                <Field data-invalid={invalid}>
                  <FieldLabel htmlFor={`${id}-category`}>
                    {t("wristband.category")}
                  </FieldLabel>
                  <SuggestionField
                    id={`${id}-category`}
                    name={field.name}
                    value={field.state.value}
                    invalid={invalid}
                    options={categories}
                    suggestionsLabel={t("wristband.suggestedCategories")}
                    placeholder={t("wristband.categoryPlaceholder")}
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

          <form.Field name="material">
            {(field) => {
              const server = fieldError(serverError, "material")
              const invalid =
                (field.state.meta.isTouched && !field.state.meta.isValid) ||
                !!server
              return (
                <Field data-invalid={invalid}>
                  <FieldLabel htmlFor={`${id}-material`}>
                    {t("wristband.material")}
                  </FieldLabel>
                  <MaterialSelect
                    id={`${id}-material`}
                    value={field.state.value}
                    invalid={invalid}
                    materials={materials}
                    onChange={(value) => {
                      field.handleChange(value)
                      field.handleBlur()
                    }}
                  />
                  {field.state.meta.isTouched && (
                    <FieldError errors={field.state.meta.errors} />
                  )}
                  {server && <FieldError>{server}</FieldError>}
                </Field>
              )
            }}
          </form.Field>
        </div>

        <form.Field name="quantity">
          {(field) => {
            const server = fieldError(serverError, "quantity")
            const parsed = parseQuantity(field.state.value)
            const invalid =
              (field.state.meta.isTouched && !parsed.ok) || !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${id}-quantity`}>
                  {t("wristband.quantity")}
                </FieldLabel>
                <Input
                  id={`${id}-quantity`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) =>
                    field.handleChange(groupDigits(event.target.value, t))
                  }
                  aria-invalid={invalid}
                  inputMode="numeric"
                  autoComplete="off"
                  className="tabular-nums"
                  placeholder={t("wristband.quantityPlaceholder")}
                  readOnly={quantityFollowsData}
                />
                {quantityFollowsData && (
                  <FieldDescription>
                    {t("wristband.quantityFollowsData")}
                  </FieldDescription>
                )}
                {!parsed.ok && field.state.meta.isTouched && (
                  <FieldError>{quantityErrorMessage(parsed.error)}</FieldError>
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

/**
 * The material, chosen from the inventory's Material category. A saved
 * material that is no longer there stays selectable, marked as such.
 */
function MaterialSelect({
  id,
  value,
  invalid,
  materials,
  onChange,
}: {
  id: string
  value: string
  invalid: boolean
  materials: ReadonlyArray<string>
  onChange: (value: string) => void
}) {
  const t = useT()
  const listed = materials.some(
    (material) => material.toLowerCase() === value.toLowerCase()
  )
  const options = [
    ...materials.map((material) => ({ value: material, label: material })),
    ...(value !== "" && !listed
      ? [{ value, label: t("wristband.materialMissing", { name: value }) }]
      : []),
  ]

  if (options.length === 0) {
    return (
      <div className="flex flex-col items-start gap-2">
        <p className="text-sm text-muted-foreground">
          {t("wristband.noMaterials")}
        </p>
        <Button
          variant="outline"
          size="sm"
          nativeButton={false}
          render={<Link to="/inventory" />}
        >
          {t("wristband.openInventory")}
        </Button>
      </div>
    )
  }

  return (
    <Select
      value={value === "" ? null : value}
      onValueChange={(next) => {
        if (typeof next === "string") onChange(next)
      }}
      items={options}
    >
      <SelectTrigger id={id} className="w-full" aria-invalid={invalid}>
        <SelectValue placeholder={t("wristband.materialPlaceholder")} />
      </SelectTrigger>
      <SelectContent>
        <SelectGroup>
          {options.map((option) => (
            <SelectItem key={option.value} value={option.value}>
              {option.label}
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  )
}
