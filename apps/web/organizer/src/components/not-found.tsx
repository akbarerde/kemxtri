import { Link } from "@tanstack/react-router"
import { useT } from "@/lib/i18n"

export function NotFound() {
  const t = useT()
  return (
    <section className="flex flex-col gap-3">
      <h1 className="font-heading text-4xl font-semibold">
        404 · {t("site.notFound")}
      </h1>
      <Link to="/" className="underline underline-offset-4">
        {t("site.backHome")}
      </Link>
    </section>
  )
}
