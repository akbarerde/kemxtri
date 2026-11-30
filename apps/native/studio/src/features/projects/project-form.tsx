import { useForm } from "@tanstack/react-form"
import {
  Field,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Textarea } from "@workspace/ui/components/textarea"

import { projectFormSchema } from "./schemas"
import type { ProjectFormValues } from "./schemas"
import type { ProjectInput } from "@/lib/ipc/bindings"
import {
  commandErrorMessage,
  fieldError,
  isCommandError,
} from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

const FIELDS = ["name", "description"]

interface ProjectFormProps {
  /** The `<form>` id, so submit buttons can live outside it (dialog footer). */
  id: string
  defaultValues: ProjectFormValues
  onSubmit: (input: ProjectInput) => void
  /** The last mutation error; field errors show under their field. */
  serverError?: unknown
}

/** Name and description fields for creating or editing a project. */
export function ProjectForm({
  id,
  defaultValues,
  onSubmit,
  serverError,
}: ProjectFormProps) {
  const t = useT()
  const form = useForm({
    defaultValues,
    validators: { onChange: projectFormSchema, onSubmit: projectFormSchema },
    onSubmit: ({ value }) =>
      onSubmit({
        name: value.name.trim(),
        description: value.description.trim(),
      }),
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
                  autoFocus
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
                  placeholder={t("projects.descriptionPlaceholder")}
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
