import { createFileRoute } from "@tanstack/react-router"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/how-to-order")({
  component: HowToOrder,
})

const steps = [
  ["home.event.title", "home.event.body"],
  ["home.choose.title", "home.choose.body"],
  ["how.artwork.title", "how.artwork.body"],
  ["home.send.title", "home.send.body"],
  ["how.delivery.title", "how.delivery.body"],
] as const

function HowToOrder() {
  const t = useT()
  return (
    <article className="flex max-w-prose flex-col gap-7">
      <h1 className="font-heading text-4xl font-semibold">{t("site.how")}</h1>
      <ol className="flex list-decimal flex-col gap-5 pl-6">
        {steps.map(([title, body]) => (
          <li key={title} className="pl-2">
            <h2 className="font-heading text-xl font-semibold">{t(title)}</h2>
            <p className="mt-1 text-muted-foreground">{t(body)}</p>
          </li>
        ))}
      </ol>
    </article>
  )
}
