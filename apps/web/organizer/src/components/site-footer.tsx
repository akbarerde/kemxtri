import { Link } from "@tanstack/react-router"
import { useT } from "@/lib/i18n"

export function SiteFooter() {
  const t = useT()
  return (
    <footer className="border-t border-border">
      <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-4 px-5 py-5 text-sm sm:px-8">
        <span className="font-medium">© KEMXTRI</span>
        <nav aria-label={t("site.contact")} className="flex flex-wrap gap-4">
          <Link to="/terms">{t("site.terms")}</Link>
          <Link to="/privacy">{t("site.privacy")}</Link>
          <Link to="/contact">{t("site.contact")}</Link>
        </nav>
      </div>
    </footer>
  )
}
