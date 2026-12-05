import { createFileRoute } from "@tanstack/react-router"
import { IconChevronDown } from "@tabler/icons-react"
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@workspace/ui/components/collapsible"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/faq")({ component: Faq })

const questions = [
  ["faq.tiers.question", "faq.tiers.answer"],
  ["faq.codes.question", "faq.codes.answer"],
  ["faq.pay.question", "faq.pay.answer"],
] as const

function Faq() {
  const t = useT()
  return (
    <section className="flex max-w-prose flex-col gap-6">
      <h1 className="font-heading text-4xl font-semibold">{t("site.faq")}</h1>
      <div>
        {questions.map(([question, answer]) => (
          <Collapsible key={question} className="border-b border-border">
            <h2>
              <CollapsibleTrigger className="group flex w-full items-center justify-between gap-3 rounded-sm py-4 text-left font-medium focus-visible:outline-2 focus-visible:outline-ring">
                {t(question)}
                <IconChevronDown
                  className="size-4 shrink-0 group-aria-expanded:rotate-180"
                  aria-hidden="true"
                />
              </CollapsibleTrigger>
            </h2>
            <CollapsibleContent className="pb-4 text-muted-foreground">
              {t(answer)}
            </CollapsibleContent>
          </Collapsible>
        ))}
      </div>
    </section>
  )
}
