import { createFileRoute } from "@tanstack/react-router"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/products")({ component: Products })

function Products() {
  const t = useT()
  return (
    <section className="flex flex-col gap-4">
      <h1 className="font-heading text-4xl font-semibold">
        {t("site.products")}
      </h1>
      <p className="text-muted-foreground">{t("products.empty")}</p>
    </section>
  )
}
