import { IconPlus, IconTrash } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Field, FieldGroup, FieldLabel } from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@workspace/ui/components/select"
import { Switch } from "@workspace/ui/components/switch"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"

import { useT } from "@/lib/i18n"
import type { OrganizerPriceDraftDto_Serialize } from "@/lib/ipc/bindings"

type TableDraft = OrganizerPriceDraftDto_Serialize["table"]
type Material = TableDraft["materials"][number]
type Tier = Material["tiers"][number]

const MAX_QTY = 100_000
const MAX_RP = 0xffff_ffff
const materialKey = (name: string) => name.toLowerCase()

export function PriceTableEditor({
  table,
  setTable,
  available,
  disabled,
}: {
  table: TableDraft
  setTable: (table: TableDraft) => void
  available: Array<string>
  disabled: boolean
}) {
  const t = useT()
  const active = new Set(
    table.materials.map((material) => materialKey(material.name))
  )
  const unused = available.filter((name) => !active.has(materialKey(name)))
  const add = unused[0]

  function updateMaterial(index: number, material: Material) {
    setTable({
      ...table,
      materials: table.materials.map((current, i) =>
        i === index ? material : current
      ),
    })
  }

  return (
    <div className="flex min-w-0 flex-col gap-5">
      <section className="min-w-0 rounded-xl border bg-card text-card-foreground">
        <header className="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-3">
          <h2 className="font-heading text-lg font-medium">
            {t("organizer.materials")}
          </h2>
          <Button
            type="button"
            variant="outline"
            disabled={disabled || !add || table.materials.length >= 20}
            onClick={() =>
              setTable({
                ...table,
                materials: [
                  ...table.materials,
                  {
                    name: add,
                    minimumQty: 1,
                    gramsPer100: 1,
                    tiers: [{ minQty: 1, priceRp: 0 }],
                  },
                ],
              })
            }
          >
            <IconPlus data-icon="inline-start" aria-hidden="true" />
            {t("organizer.addMaterial")}
          </Button>
        </header>
        {table.materials.length > 0 && (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="w-52">
                  {t("organizer.material")}
                </TableHead>
                <TableHead className="w-28">{t("organizer.minimum")}</TableHead>
                <TableHead className="w-28">{t("organizer.grams")}</TableHead>
                <TableHead>{t("organizer.tiers")}</TableHead>
                <TableHead>
                  <span className="sr-only">{t("organizer.materials")}</span>
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {table.materials.map((material, index) => {
                const id = `organizer-material-${index}`
                const materialName = materialKey(material.name)
                const found = available.find(
                  (name) => materialKey(name) === materialName
                )
                const items = [material.name, ...unused].map((name) => ({
                  value: name,
                  label: name,
                }))
                return (
                  <TableRow key={index}>
                    <TableCell className="align-top">
                      <Select
                        value={material.name}
                        items={items}
                        disabled={disabled}
                        onValueChange={(name) => {
                          if (name) updateMaterial(index, { ...material, name })
                        }}
                      >
                        <SelectTrigger
                          aria-label={t("organizer.materialNumber", {
                            count: index + 1,
                          })}
                          className="w-full"
                        >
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
                      {!found && (
                        <p className="mt-2 max-w-52 text-xs wrap-break-word whitespace-normal text-destructive">
                          {t("organizer.materialMissing")}
                        </p>
                      )}
                    </TableCell>
                    <TableCell className="align-top">
                      <NumberInput
                        id={id + "-min"}
                        label={t("organizer.minimum")}
                        value={material.minimumQty}
                        min={1}
                        max={MAX_QTY}
                        onChange={(minimumQty) =>
                          updateMaterial(index, { ...material, minimumQty })
                        }
                      />
                    </TableCell>
                    <TableCell className="align-top">
                      <NumberInput
                        id={id + "-grams"}
                        label={t("organizer.grams")}
                        value={material.gramsPer100}
                        min={1}
                        max={MAX_QTY}
                        onChange={(gramsPer100) =>
                          updateMaterial(index, { ...material, gramsPer100 })
                        }
                      />
                    </TableCell>
                    <TableCell className="align-top">
                      <Tiers
                        id={id}
                        tiers={material.tiers}
                        onChange={(tiers) =>
                          updateMaterial(index, { ...material, tiers })
                        }
                      />
                    </TableCell>
                    <TableCell className="w-10 align-top">
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        aria-label={t("organizer.removeMaterial", {
                          name: material.name,
                        })}
                        onClick={() =>
                          setTable({
                            ...table,
                            materials: table.materials.filter(
                              (_, i) => i !== index
                            ),
                          })
                        }
                      >
                        <IconTrash />
                      </Button>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        )}
        {!table.materials.length && !available.length && (
          <p className="p-4 text-sm text-muted-foreground">
            {t("organizer.noMaterials")}
          </p>
        )}
      </section>
      <PriceDefaults table={table} setTable={setTable} />
    </div>
  )
}

function Tiers({
  id,
  tiers,
  onChange,
}: {
  id: string
  tiers: Array<Tier>
  onChange: (tiers: Array<Tier>) => void
}) {
  const t = useT()
  const nextMin = (tiers.at(-1)?.minQty || 1) + 1
  function update(index: number, tier: Tier) {
    onChange(tiers.map((current, i) => (i === index ? tier : current)))
  }

  return (
    <div className="flex min-w-52 flex-col items-start gap-2">
      <div className="grid w-full grid-cols-[minmax(0,1fr)_minmax(0,1fr)_2rem] items-center gap-2">
        <span className="text-xs text-muted-foreground">
          {t("organizer.tierMinimum")}
        </span>
        <span className="text-xs text-muted-foreground">
          {t("organizer.tierPrice")}
        </span>
        <span />
        {tiers.map((tier, index) => (
          <div className="contents" key={index}>
            <NumberInput
              id={`${id}-tier-${index}-qty`}
              label={t("organizer.tierMinimum")}
              value={tier.minQty}
              min={1}
              max={MAX_QTY}
              readOnly={index === 0}
              onChange={(minQty) => update(index, { ...tier, minQty })}
            />
            <NumberInput
              id={`${id}-tier-${index}-price`}
              label={t("organizer.tierPrice")}
              value={tier.priceRp}
              onChange={(priceRp) => update(index, { ...tier, priceRp })}
            />
            {index > 0 ? (
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={t("organizer.removeTier", { count: index + 1 })}
                onClick={() => onChange(tiers.filter((_, i) => i !== index))}
              >
                <IconTrash />
              </Button>
            ) : (
              <span />
            )}
          </div>
        ))}
      </div>
      <Button
        type="button"
        variant="ghost"
        size="sm"
        disabled={tiers.length >= 10 || nextMin > MAX_QTY}
        onClick={() =>
          onChange([
            ...tiers,
            { minQty: nextMin, priceRp: tiers.at(-1)?.priceRp ?? 0 },
          ])
        }
      >
        <IconPlus data-icon="inline-start" aria-hidden="true" />
        {t("organizer.addTier")}
      </Button>
    </div>
  )
}

function PriceDefaults({
  table,
  setTable,
}: {
  table: TableDraft
  setTable: (table: TableDraft) => void
}) {
  const t = useT()
  const tax = table.taxRateBp
  return (
    <section className="flex flex-col gap-4 rounded-xl border bg-card p-4 text-card-foreground">
      <h2 className="font-heading text-lg font-medium">
        {t("organizer.defaults")}
      </h2>
      <FieldGroup className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        <PriceField
          id="organizer-qr"
          label={t("organizer.qr")}
          value={table.qrRp}
          onChange={(qrRp) => setTable({ ...table, qrRp })}
        />
        <PriceField
          id="organizer-number"
          label={t("organizer.number")}
          value={table.numberRp}
          onChange={(numberRp) => setTable({ ...table, numberRp })}
        />
        <PriceField
          id="organizer-tax-rate"
          label={t("organizer.taxRate")}
          value={tax === null ? 0 : tax / 100}
          max={100}
          step={0.01}
          disabled={tax === null}
          onChange={(rate) =>
            setTable({ ...table, taxRateBp: Math.round(rate * 100) })
          }
        />
        <PriceField
          id="organizer-lead-days"
          label={t("organizer.leadDays")}
          value={table.leadDays}
          max={60}
          onChange={(leadDays) => setTable({ ...table, leadDays })}
        />
        <PriceField
          id="organizer-quote-above"
          label={t("organizer.quoteAbove")}
          value={table.quoteAbove}
          min={1}
          max={MAX_QTY}
          onChange={(quoteAbove) => setTable({ ...table, quoteAbove })}
        />
        <Field orientation="horizontal" className="self-end">
          <Switch
            id="organizer-tax"
            aria-labelledby="organizer-tax-label"
            checked={tax !== null}
            onCheckedChange={(on) =>
              setTable({ ...table, taxRateBp: on ? 1100 : null })
            }
          />
          <FieldLabel id="organizer-tax-label" htmlFor="organizer-tax">
            {t("organizer.tax")}
          </FieldLabel>
        </Field>
      </FieldGroup>
    </section>
  )
}

interface NumericProps {
  id: string
  label: string
  value: number
  onChange: (value: number) => void
  min?: number
  max?: number
  step?: number
  readOnly?: boolean
  disabled?: boolean
}

function PriceField(props: NumericProps) {
  return (
    <Field>
      <FieldLabel htmlFor={props.id}>{props.label}</FieldLabel>
      <NumberInput {...props} />
    </Field>
  )
}

function NumberInput({
  id,
  label,
  value,
  onChange,
  min = 0,
  max = MAX_RP,
  step = 1,
  readOnly,
  disabled,
}: NumericProps) {
  return (
    <Input
      id={id}
      aria-label={label}
      type="number"
      value={Number.isNaN(value) ? "" : value}
      min={min}
      max={max}
      step={step}
      readOnly={readOnly}
      disabled={disabled}
      required
      onChange={(event) => onChange(event.currentTarget.valueAsNumber)}
    />
  )
}
