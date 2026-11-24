import { useForm } from "@tanstack/react-form"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Switch } from "@workspace/ui/components/switch"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { CategoryField } from "./category-field"
import { formatQuantity, parseQuantity } from "./quantity"
import { toWristbandInput, wristbandFormSchema } from "./schemas"
import type { WristbandFormValues } from "./schemas"
import type { WristbandInput } from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"

const ID = "wristband"
const SERVER_FIELDS = ["name", "category", "quantity"]

interface WristbandFormProps {
  defaultValues: WristbandFormValues
  onSubmit: (input: WristbandInput) => void
  submitLabel: string
  pending: boolean
  /** The last mutation error; field errors show under their field. */
  serverError?: unknown
  /** Extra actions next to submit, such as Cancel. */
  actions?: React.ReactNode
  /** Exported: the security cut and add-ons can't change. */
  locked?: boolean
  /** Imported or typed codes set the quantity, so it is read-only here. */
  quantityFollowsCodes?: boolean
}

/** Name, category, quantity, security cut and add-ons of one wristband. */
export function WristbandForm({
  defaultValues,
  onSubmit,
  submitLabel,
  pending,
  serverError,
  actions,
  locked = false,
  quantityFollowsCodes = false,
}: WristbandFormProps) {
  const form = useForm({
    defaultValues,
    validators: {
      onChange: wristbandFormSchema,
      onSubmit: wristbandFormSchema,
    },
    onSubmit: ({ value }) => onSubmit(toWristbandInput(value)),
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
      noValidate
      className="flex max-w-lg flex-col gap-6"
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
                <FieldLabel htmlFor={`${ID}-name`}>Name</FieldLabel>
                <Input
                  id={`${ID}-name`}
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

        <form.Field name="category">
          {(field) => {
            const server = fieldError(serverError, "category")
            const invalid =
              (field.state.meta.isTouched && !field.state.meta.isValid) ||
              !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${ID}-category`}>Category</FieldLabel>
                <CategoryField
                  id={`${ID}-category`}
                  name={field.name}
                  value={field.state.value}
                  invalid={invalid}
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

        <form.Field name="quantity">
          {(field) => {
            const server = fieldError(serverError, "quantity")
            const parsed = parseQuantity(field.state.value)
            const invalid =
              (field.state.meta.isTouched && !parsed.ok) || !!server
            return (
              <Field data-invalid={invalid}>
                <FieldLabel htmlFor={`${ID}-quantity`}>Quantity</FieldLabel>
                <Input
                  id={`${ID}-quantity`}
                  name={field.name}
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                  aria-invalid={invalid}
                  inputMode="numeric"
                  autoComplete="off"
                  className="tabular-nums"
                  placeholder="For example 10.000"
                  readOnly={quantityFollowsCodes}
                />
                {quantityFollowsCodes && (
                  <FieldDescription>
                    The quantity follows the imported codes. Import or add codes
                    in the Data step to change it.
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

        <form.Field name="securityCut">
          {(field) => (
            <Field>
              <FieldLabel id={`${ID}-security-cut`}>Security cut</FieldLabel>
              <ToggleGroup
                aria-labelledby={`${ID}-security-cut`}
                variant="outline"
                disabled={locked}
                value={[field.state.value]}
                onValueChange={(next: Array<unknown>) => {
                  // A security cut is always set: ignore deselecting.
                  const value = next[0]
                  if (value === "left" || value === "right") {
                    field.handleChange(value)
                  }
                }}
              >
                <ToggleGroupItem value="left">Left</ToggleGroupItem>
                <ToggleGroupItem value="right">Right</ToggleGroupItem>
              </ToggleGroup>
              <FieldDescription>
                The end of the artwork that carries the closure tab.
              </FieldDescription>
            </Field>
          )}
        </form.Field>

        <FieldSet>
          <FieldLegend variant="label">Add-ons</FieldLegend>
          <FieldGroup className="gap-3">
            <form.Field name="qrCode">
              {(field) => (
                <Field orientation="horizontal">
                  <Switch
                    id={`${ID}-qr-code`}
                    disabled={locked}
                    checked={field.state.value}
                    onCheckedChange={(checked) => field.handleChange(checked)}
                  />
                  <FieldContent>
                    <FieldLabel htmlFor={`${ID}-qr-code`}>QR code</FieldLabel>
                    <FieldDescription>
                      A unique code per wristband, printed as QR and text.
                    </FieldDescription>
                  </FieldContent>
                </Field>
              )}
            </form.Field>
            <form.Field name="sequentialNumber">
              {(field) => (
                <Field orientation="horizontal">
                  <Switch
                    id={`${ID}-sequential-number`}
                    disabled={locked}
                    checked={field.state.value}
                    onCheckedChange={(checked) => field.handleChange(checked)}
                  />
                  <FieldContent>
                    <FieldLabel htmlFor={`${ID}-sequential-number`}>
                      Sequential number
                    </FieldLabel>
                    <FieldDescription>
                      A running number, for example VVIP-000001.
                    </FieldDescription>
                  </FieldContent>
                </Field>
              )}
            </form.Field>
          </FieldGroup>
        </FieldSet>

        {formError && <FieldError>{formError}</FieldError>}
      </FieldGroup>

      <div className="flex gap-2">
        <Button type="submit" disabled={pending}>
          {submitLabel}
        </Button>
        {actions}
      </div>
    </form>
  )
}
