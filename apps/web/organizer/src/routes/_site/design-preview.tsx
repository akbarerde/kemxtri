import { useMutation } from "@tanstack/react-query"
import { createFileRoute, notFound } from "@tanstack/react-router"
import { useState } from "react"
import type { ComponentProps, FormEvent } from "react"
import { Button } from "@workspace/ui/components/button"
import { Checkbox } from "@workspace/ui/components/checkbox"
import {
  Field,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import {
  fitOptions,
  fixtureRequest,
  getDesignFixture,
  renderDesignFixture,
  rgbHex,
} from "@/lib/design-proof"
import type { ArtworkFit, FixtureDraft } from "@/lib/design-proof"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n/en"

export const Route = createFileRoute("/_site/design-preview")({
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound()
  },
  loader: getDesignFixture,
  component: DesignPreview,
})

function DesignPreview() {
  const draft = Route.useLoaderData()
  const t = useT()
  return (
    <section className="mx-auto flex max-w-3xl flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold">
          {t("design.title")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("design.fixture")}</p>
      </header>
      {draft ? (
        <DesignForm draft={draft} />
      ) : (
        <p role="status">{t("design.unavailable")}</p>
      )}
    </section>
  )
}

function DesignForm({ draft }: { draft: FixtureDraft }) {
  const t = useT()
  const [number, setNumber] = useState(true)
  const [qr, setQr] = useState(true)
  const [fit, setFit] = useState<ArtworkFit>("exact")
  const preview = useMutation({ mutationFn: renderDesignFixture })
  const busy = preview.isPending
  const image =
    preview.data && "image" in preview.data ? preview.data.image : undefined
  const error =
    preview.data && "error" in preview.data
      ? preview.data.error
      : preview.isError
        ? "unavailable"
        : undefined
  const serial = draft.number
  const code = draft.qr

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy) return
    preview.mutate(
      fixtureRequest(new FormData(event.currentTarget), { number, qr }, fit)
    )
  }

  return (
    <form
      onSubmit={submit}
      onChange={() => preview.reset()}
      className="flex flex-col gap-6"
    >
      <section
        aria-label={t("design.preview")}
        aria-busy={busy}
        className="flex flex-col gap-2"
      >
        <div className="flex min-h-20 items-center justify-center rounded-lg border border-border bg-muted/50 px-4 py-3">
          {image ? (
            <img
              src={image}
              alt={t("design.preview")}
              className="h-auto w-full rounded-sm"
              width={1200}
              height={107}
            />
          ) : (
            <p role="status" className="text-sm text-muted-foreground">
              {t(busy ? "design.rendering" : "design.empty")}
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <p className="text-xs text-muted-foreground">
            {t("design.dimensions")}
          </p>
          <Button type="submit" disabled={busy}>
            {t(busy ? "design.rendering" : "design.render")}
          </Button>
        </div>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {t(
              error === "artwork" || error === "prefix"
                ? `design.error.${error}`
                : `design.${error}`
            )}
          </p>
        )}
      </section>
      <FieldSet disabled={busy}>
        <FieldGroup className="grid sm:grid-cols-[1fr_2fr_1fr]">
          <EditorInput
            name="quantity"
            label="products.quantity"
            type="number"
            min={1}
            max={1_000_000}
            defaultValue={draft.quantity}
          />
          <Field>
            <FieldLabel htmlFor="artwork">{t("design.artwork")}</FieldLabel>
            <Input
              id="artwork"
              name="artwork"
              type="file"
              accept="image/png,image/jpeg,application/pdf"
              aria-describedby="design-file-help"
            />
            <p id="design-file-help" className="text-xs text-muted-foreground">
              {t("design.fileHelp")}
            </p>
          </Field>
          <Field>
            <FieldLabel htmlFor="design-fit">{t("design.fit")}</FieldLabel>
            <Select
              items={fitOptions.map((value) => ({
                value,
                label: t(`design.fit.${value}`),
              }))}
              value={fit}
              disabled={busy}
              onValueChange={(value) => {
                if (value) {
                  setFit(value)
                  preview.reset()
                }
              }}
            >
              <SelectTrigger id="design-fit">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {fitOptions.map((value) => (
                  <SelectItem key={value} value={value}>
                    {t(`design.fit.${value}`)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
        </FieldGroup>
        <FieldSet className="border-t pt-5">
          <FieldLegend>{t("products.addons")}</FieldLegend>
          <FieldGroup className="grid sm:grid-cols-2">
            <Field orientation="horizontal">
              <Checkbox
                id="design-number"
                checked={number}
                disabled={busy}
                onCheckedChange={(value) => {
                  setNumber(value)
                  preview.reset()
                }}
              />
              <FieldLabel htmlFor="design-number">
                {t("products.number")}
              </FieldLabel>
            </Field>
            <Field orientation="horizontal">
              <Checkbox
                id="design-qr"
                checked={qr}
                disabled={busy}
                onCheckedChange={(value) => {
                  setQr(value)
                  preview.reset()
                }}
              />
              <FieldLabel htmlFor="design-qr">{t("products.qr")}</FieldLabel>
            </Field>
          </FieldGroup>
        </FieldSet>
        <FieldSet className={number ? "min-w-0" : "hidden"} disabled={!number}>
          <FieldLegend>{t("products.number")}</FieldLegend>
          <FieldGroup className="grid grid-cols-2 gap-x-3 gap-y-4 sm:grid-cols-4">
            <EditorInput
              name="number-prefix"
              label="design.prefix"
              defaultValue={serial.prefix}
              maxLength={4}
              pattern="[A-Za-z0-9]{0,4}"
            />
            <EditorInput
              name="number-start"
              label="design.start"
              type="number"
              min={0}
              max={999_999}
              defaultValue={serial.start_from}
            />
            <EditorInput
              name="number-digits"
              label="design.digits"
              type="number"
              min={1}
              max={6}
              defaultValue={serial.digits}
            />
            <EditorInput
              name="number-color"
              label="design.color"
              type="color"
              defaultValue={rgbHex(serial.rgb)}
            />
            <EditorInput
              name="number-x"
              label="design.x"
              type="number"
              min={0}
              step="any"
              defaultValue={serial.rect.x_mm}
            />
            <EditorInput
              name="number-y"
              label="design.y"
              type="number"
              min={0}
              step="any"
              defaultValue={serial.rect.y_mm}
            />
            <EditorInput
              name="number-width"
              label="design.width"
              type="number"
              min={0.01}
              step="any"
              defaultValue={serial.rect.width_mm}
            />
            <EditorInput
              name="number-height"
              label="design.height"
              type="number"
              min={0.01}
              step="any"
              defaultValue={serial.rect.height_mm}
            />
            <EditorInput
              name="number-size"
              label="design.fontSize"
              type="number"
              min={0.01}
              step="any"
              defaultValue={serial.size_pt}
            />
          </FieldGroup>
        </FieldSet>
        <FieldSet className={qr ? "min-w-0" : "hidden"} disabled={!qr}>
          <FieldLegend>{t("products.qr")}</FieldLegend>
          <FieldGroup className="grid grid-cols-2 gap-x-3 gap-y-4 sm:grid-cols-4">
            <EditorInput
              name="qr-prefix"
              label="design.prefix"
              defaultValue={code.prefix}
              maxLength={4}
              pattern="[A-Za-z0-9]{0,4}"
            />
            <EditorInput
              name="qr-digits"
              label="design.digits"
              type="number"
              min={1}
              max={10}
              defaultValue={code.uid_digits}
            />
            <EditorInput
              name="qr-color"
              label="design.color"
              type="color"
              defaultValue={rgbHex(code.rgb)}
            />
            <EditorInput
              name="qr-size"
              label="design.qrSize"
              type="number"
              min={0.01}
              step="any"
              defaultValue={code.size_mm}
            />
            <EditorInput
              name="qr-x"
              label="design.x"
              type="number"
              min={0}
              step="any"
              defaultValue={code.x_mm}
            />
            <EditorInput
              name="qr-y"
              label="design.y"
              type="number"
              min={0}
              step="any"
              defaultValue={code.y_mm}
            />
          </FieldGroup>
        </FieldSet>
      </FieldSet>
    </form>
  )
}

function EditorInput({
  name,
  label,
  ...props
}: ComponentProps<typeof Input> & { name: string; label: MessageKey }) {
  const t = useT()
  return (
    <Field>
      <FieldLabel htmlFor={name}>{t(label)}</FieldLabel>
      <Input
        id={name}
        name={name}
        required={props.type === "number"}
        {...props}
      />
    </Field>
  )
}
