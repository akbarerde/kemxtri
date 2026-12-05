import { createFileRoute, Link } from "@tanstack/react-router"
import {
  IconArrowRight,
  IconCalendarEvent,
  IconSend,
  IconTicket,
} from "@tabler/icons-react"
import { buttonVariants } from "@workspace/ui/components/button"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/")({ component: HomePage })

const steps = [
  {
    icon: IconCalendarEvent,
    title: "home.event.title",
    body: "home.event.body",
  },
  { icon: IconTicket, title: "home.choose.title", body: "home.choose.body" },
  { icon: IconSend, title: "home.send.title", body: "home.send.body" },
] as const

function HomePage() {
  const t = useT()
  return (
    <div className="flex flex-col gap-12 sm:gap-20">
      <section className="flex max-w-3xl flex-col items-start gap-5 sm:py-6">
        <h1 className="font-heading text-5xl leading-none font-semibold tracking-tight text-balance sm:text-7xl">
          {t("home.title")}
        </h1>
        <p className="max-w-xl text-lg text-pretty text-muted-foreground">
          {t("home.description")}
        </p>
        <div className="flex flex-wrap items-center gap-3">
          <Link to="/sign-up" className={buttonVariants({ size: "lg" })}>
            {t("site.signUp")}{" "}
            <IconArrowRight data-icon="inline-end" aria-hidden="true" />
          </Link>
          <Link
            to="/products"
            className={buttonVariants({ variant: "outline", size: "lg" })}
          >
            {t("site.products")}
          </Link>
        </div>
      </section>
      <section className="flex flex-col gap-5" aria-labelledby="order-steps">
        <h2 id="order-steps" className="font-heading text-2xl font-semibold">
          {t("home.steps")}
        </h2>
        <ol className="grid gap-x-8 gap-y-6 md:grid-cols-3">
          {steps.map(({ icon: Icon, title, body }) => (
            <li
              key={title}
              className="flex flex-col items-start gap-2 border-t border-border pt-4"
            >
              <Icon className="size-5" aria-hidden="true" />
              <h3 className="font-heading text-lg font-semibold">{t(title)}</h3>
              <p className="max-w-prose text-sm text-muted-foreground">
                {t(body)}
              </p>
            </li>
          ))}
        </ol>
      </section>
    </div>
  )
}
