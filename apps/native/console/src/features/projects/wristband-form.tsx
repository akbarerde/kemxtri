import { useQuery } from "@tanstack/react-query"
import { useForm } from "@tanstack/react-form"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Textarea } from "@workspace/ui/components/textarea"

import { parseQuantity } from "./quantity"
import { categoriesQuery, materialsQuery } from "./queries"
import {
  quantityErrorMessage,
  toWristbandInput,
  wristbandFormSchema,
} from "./schemas"
import type { WristbandFormValues } from "./schemas"
import { SuggestionField } from "./suggestion-field"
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
  const { data: materials = [] } = useQuery(materialsQuery)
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
                  <SuggestionField
                    id={`${id}-material`}
                    name={field.name}
                    value={field.state.value}
                    invalid={invalid}
                    options={materials}
                    suggestionsLabel={t("wristband.suggestedMaterials")}
                    placeholder={t("wristband.materialPlaceholder")}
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
