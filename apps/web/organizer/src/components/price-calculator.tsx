import { useMutation } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { useState } from "react"
import type { FormEvent } from "react"
import { Button } from "@workspace/ui/components/button"
import { Card, CardContent, CardHeader } from "@workspace/ui/components/card"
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
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { useT } from "@/lib/i18n"
import { en } from "@/lib/i18n/en"
import type { MessageKey } from "@/lib/i18n/en"
import type { PriceItem, PriceTable, Quote } from "@/lib/protocol.gen"
import { quote } from "@/lib/organizer"

export function PriceCalculator({ table }: { table: PriceTable }) {
  const t = useT()
  const [material, setMaterial] = useState(table.materials[0].name)
  const [qr, setQr] = useState(false)
  const [number, setNumber] = useState(false)
  const estimate = useMutation({
    mutationFn: (item: PriceItem) => quote({ data: [item] }),
  })

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    estimate.mutate({
      material,
      quantity: Number(form.get("quantity")),
      qr,
      number,
    })
  }

  const failed = estimate.data?.ok === false ? estimate.data : undefined
  const errorKey =
    failed && Object.hasOwn(en, failed.key)
      ? (failed.key as MessageKey)
      : "error.organizer.engineUnavailable"
  const items = table.materials.map(({ name }) => ({
    value: name,
    label: name,
  }))

  return (
    <Card>
      <CardHeader>
        <h2 className="font-heading text-xl font-semibold">
          {t("products.calculator")}
        </h2>
      </CardHeader>
      <CardContent>
        <form onSubmit={submit} className="flex flex-col gap-5">
          <FieldGroup>
            <Field>
              <FieldLabel htmlFor="estimate-material">
                {t("products.material")}
              </FieldLabel>
              <Select
                items={items}
                value={material}
                disabled={estimate.isPending}
                onValueChange={(value) => {
                  if (value) setMaterial(value)
                  estimate.reset()
                }}
              >
                <SelectTrigger id="estimate-material">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectGroup>
                    {items.map(({ value, label }) => (
                      <SelectItem key={value} value={value}>
                        {label}
                      </SelectItem>
                    ))}
                  </SelectGroup>
                </SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="estimate-quantity">
                {t("products.quantity")}
              </FieldLabel>
              <Input
                id="estimate-quantity"
                name="quantity"
                type="number"
                min="1"
                max="100000"
                required
                defaultValue={table.materials[0].minimumQty}
                disabled={estimate.isPending}
                aria-invalid={
                  failed?.key === "error.organizer.belowMinimum" ||
                  failed?.key === "error.organizer.quantity"
                }
                aria-describedby={failed ? "estimate-error" : undefined}
                onChange={() => estimate.reset()}
              />
            </Field>
            <FieldSet>
              <FieldLegend>{t("products.addons")}</FieldLegend>
              <FieldGroup data-slot="checkbox-group">
                <Field orientation="horizontal">
                  <Checkbox
                    id="estimate-qr"
                    aria-labelledby="estimate-qr-label"
                    checked={qr}
                    disabled={estimate.isPending}
                    onCheckedChange={(checked) => {
                      setQr(checked)
                      estimate.reset()
                    }}
                  />
                  <FieldLabel id="estimate-qr-label" htmlFor="estimate-qr">
                    {t("products.qr")}
                  </FieldLabel>
                </Field>
                <Field orientation="horizontal">
                  <Checkbox
                    id="estimate-number"
                    aria-labelledby="estimate-number-label"
                    checked={number}
                    disabled={estimate.isPending}
                    onCheckedChange={(checked) => {
                      setNumber(checked)
                      estimate.reset()
                    }}
                  />
                  <FieldLabel
                    id="estimate-number-label"
                    htmlFor="estimate-number"
                  >
                    {t("products.number")}
                  </FieldLabel>
                </Field>
              </FieldGroup>
            </FieldSet>
          </FieldGroup>
          <Button type="submit" disabled={estimate.isPending}>
            {t(estimate.isPending ? "auth.busy" : "products.calculate")}
          </Button>
          {(failed || estimate.isError) && (
            <p
              id="estimate-error"
              role="alert"
              className="text-sm text-destructive"
            >
              {t(errorKey, failed?.params)}
              {failed?.requestId && (
                <span className="mt-1 block text-xs break-all">
                  {t("products.requestReference", { id: failed.requestId })}
                </span>
              )}
            </p>
          )}
          {estimate.data?.ok && <Estimate result={estimate.data.quote} />}
        </form>
      </CardContent>
    </Card>
  )
}

function Estimate({ result }: { result: Quote }) {
  const t = useT()
  if (result.needsQuote) {
    return (
      <Link
        to="/contact"
        className="text-sm underline underline-offset-4"
        role="status"
      >
        {t("products.quoteRequired")}
      </Link>
    )
  }
  const { subtotalRp, taxRp, totalRp } = result
  if (subtotalRp === null || taxRp === null || totalRp === null)
    return <p role="alert">{t("error.organizer.engineUnavailable")}</p>
  return (
    <div
      role="status"
      className="flex flex-col gap-2 border-t border-border pt-4"
    >
      <dl className="grid grid-cols-2 gap-2 text-sm tabular-nums">
        <dt>{t("products.subtotal")}</dt>
        <dd className="text-right">Rp{t.count(subtotalRp)}</dd>
        <dt>{t("products.tax")}</dt>
        <dd className="text-right">Rp{t.count(taxRp)}</dd>
        <dt className="font-semibold">{t("products.total")}</dt>
        <dd className="text-right font-semibold">Rp{t.count(totalRp)}</dd>
      </dl>
      <p className="text-sm text-muted-foreground">
        {t("products.noShipping")}
      </p>
    </div>
  )
}
