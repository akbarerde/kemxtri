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

import { formatQuantity, parseQuantity } from "./quantity"
import { categoriesQuery, materialsQuery } from "./queries"
import { toWristbandInput, wristbandFormSchema } from "./schemas"
import type { WristbandFormValues } from "./schemas"
import { SuggestionField } from "./suggestion-field"
import type { SecurityCutDto, WristbandInput } from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"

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
export function WristbandForm({
  id,
  defaultValues,
  securityCut,
  onSubmit,
  serverError,
  quantityFollowsData = false,
}: WristbandFormProps) {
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
                <FieldLabel htmlFor={`${id}-name`}>Name</FieldLabel>
                <Input
                  id={`${id}-name`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  autoComplete="off"
                  placeholder="For example VIP Day 1"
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
                  Description
                </FieldLabel>
                <Textarea
                  id={`${id}-description`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  rows={2}
                  placeholder="Optional, for example the gate or the day"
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
                  <FieldLabel htmlFor={`${id}-category`}>Category</FieldLabel>
                  <SuggestionField
                    id={`${id}-category`}
                    name={field.name}
                    value={field.state.value}
                    invalid={invalid}
                    options={categories}
                    suggestionsLabel="Suggested categories"
                    placeholder="For example VVIP, Crew, GA"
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
                  <FieldLabel htmlFor={`${id}-material`}>Material</FieldLabel>
                  <SuggestionField
                    id={`${id}-material`}
                    name={field.name}
                    value={field.state.value}
                    invalid={invalid}
                    options={materials}
                    suggestionsLabel="Suggested materials"
                    placeholder="For example Tyvek, Vinyl, Satin"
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
                <FieldLabel htmlFor={`${id}-quantity`}>Quantity</FieldLabel>
                <Input
                  id={`${id}-quantity`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  inputMode="numeric"
                  autoComplete="off"
                  className="tabular-nums"
                  placeholder="For example 10.000"
                  readOnly={quantityFollowsData}
                />
                {quantityFollowsData && (
                  <FieldDescription>
                    The quantity follows the imported data. Import a new file in
                    the Data tab to change it.
                  </FieldDescription>
                )}
                {parsed.ok ? (
                  <FieldDescription className="tabular-nums">
                    = {formatQuantity(parsed.value)}{" "}
                    {parsed.value === 1 ? "wristband" : "wristbands"}
                  </FieldDescription>
                ) : (
                  field.state.meta.isTouched && (
                    <FieldError>{parsed.error}</FieldError>
                  )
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
