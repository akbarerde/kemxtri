import { createFileRoute } from "@tanstack/react-router"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@workspace/ui/components/table"
import { PriceCalculator } from "@/components/price-calculator"
import { useT } from "@/lib/i18n"
import { getPriceTable } from "@/lib/organizer"
import type { MaterialPrice } from "@/lib/protocol.gen"

export const Route = createFileRoute("/_site/products")({
  // A price list that cannot be read (the database is briefly down) is shown
  // as unavailable instead of failing the whole page.
  loader: async () => {
    try {
      return { table: await getPriceTable(), unavailable: false }
    } catch {
      return { table: null, unavailable: true }
    }
  },
  component: Products,
})

function Products() {
  const t = useT()
  const { table, unavailable } = Route.useLoaderData()
  return (
    <section className="flex flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold">
          {t("site.products")}
        </h1>
        {table && (
          <p className="text-muted-foreground">
            {t("products.lead", { count: table.leadDays })}
          </p>
        )}
      </header>
      {table ? (
        <div className="grid items-start gap-8 lg:grid-cols-5">
          <div className="flex flex-col gap-6 lg:col-span-3">
            {table.materials.map((material) => (
              <MaterialTiers key={material.name} material={material} />
            ))}
            <section className="flex flex-col gap-3 border-t border-border pt-5">
              <h2 className="font-heading text-xl font-semibold">
                {t("products.addons")}
              </h2>
              <dl className="grid max-w-sm grid-cols-2 gap-2 text-sm">
                <dt>{t("products.qr")}</dt>
                <dd className="text-right tabular-nums">
                  {t("products.each", { price: `Rp${t.count(table.qrRp)}` })}
                </dd>
                <dt>{t("products.number")}</dt>
                <dd className="text-right tabular-nums">
                  {t("products.each", {
                    price: `Rp${t.count(table.numberRp)}`,
                  })}
                </dd>
              </dl>
              <p className="text-sm text-muted-foreground">
                {table.taxRateBp === null
                  ? t("products.taxOff")
                  : t("products.taxNote", {
                      rate: t.number(table.taxRateBp / 100),
                    })}
              </p>
            </section>
          </div>
          <div className="lg:col-span-2">
            <PriceCalculator key={table.version} table={table} />
          </div>
        </div>
      ) : (
        <p
          className="text-muted-foreground"
          role={unavailable ? "alert" : undefined}
        >
          {t(unavailable ? "error.organizer.priceTable" : "products.empty")}
        </p>
      )}
    </section>
  )
}

function MaterialTiers({ material }: { material: MaterialPrice }) {
  const t = useT()
  return (
    <section className="flex flex-col gap-2">
      <h2 className="font-heading text-xl font-semibold">{material.name}</h2>
      <p className="text-sm text-muted-foreground">
        {t("products.minimum", { count: material.minimumQty })}
      </p>
      <Table aria-label={material.name}>
        <TableHeader>
          <TableRow>
            <TableHead>{t("products.quantity")}</TableHead>
            <TableHead className="text-right">
              {t("products.tierPrice")}
            </TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {material.tiers.map((tier) => (
            <TableRow key={tier.minQty}>
              <TableCell>
                {t("products.tier", { count: tier.minQty })}
              </TableCell>
              <TableCell className="text-right tabular-nums">
                Rp{t.count(tier.priceRp)}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </section>
  )
}
