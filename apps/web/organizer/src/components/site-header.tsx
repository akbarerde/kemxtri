import { Link, useMatch } from "@tanstack/react-router"
import { KemxtriLogo } from "@workspace/ui/brand/kemxtri"
import { buttonVariants } from "@workspace/ui/components/button"
import { useT } from "@/lib/i18n"
import { LanguageSwitch } from "./language-switch"

export function SiteHeader() {
  const t = useT()
  const signedIn = useMatch({
    from: "/_site",
    shouldThrow: false,
    select: (match) => match.loaderData?.signedIn,
  })
  return (
    <header className="border-b border-border">
      <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-x-5 gap-y-3 px-5 py-3 sm:px-8">
        <Link
          to="/"
          aria-label={t("site.home")}
          className="rounded-sm focus-visible:outline-2 focus-visible:outline-ring"
        >
          <KemxtriLogo className="h-5 text-foreground" />
        </Link>
        <nav
          aria-label={t("site.title")}
          className="order-last flex w-full flex-wrap items-center gap-x-5 gap-y-2 text-sm font-medium md:order-none md:w-auto"
        >
          <Link
            to="/products"
            activeProps={{ className: "underline underline-offset-4" }}
          >
            {t("site.products")}
          </Link>
          <Link
            to="/how-to-order"
            activeProps={{ className: "underline underline-offset-4" }}
          >
            {t("site.how")}
          </Link>
          <Link
            to="/faq"
            activeProps={{ className: "underline underline-offset-4" }}
          >
            {t("site.faq")}
          </Link>
        </nav>
        <div className="flex flex-wrap items-center gap-2">
          <LanguageSwitch />
          <Link
            to={signedIn ? "/account" : "/sign-in"}
            className={buttonVariants({ variant: "outline" })}
          >
            {t(signedIn ? "account.title" : "site.signIn")}
          </Link>
        </div>
      </div>
    </header>
  )
}
