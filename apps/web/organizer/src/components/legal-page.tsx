import type { MessageKey } from "@/lib/i18n/en"
import { useT } from "@/lib/i18n"

export function LegalPage({
  title,
  sections,
}: {
  title: MessageKey
  sections: ReadonlyArray<readonly [MessageKey, MessageKey]>
}) {
  const t = useT()
  return (
    <article className="flex max-w-prose flex-col gap-5">
      <h1 className="font-heading text-4xl font-semibold">{t(title)}</h1>
      <p className="text-sm text-muted-foreground">{t("legal.draft")}</p>
      {sections.map(([heading, body]) => (
        <section key={heading}>
          <h2 className="font-heading text-xl font-semibold">{t(heading)}</h2>
          <p className="mt-1 text-muted-foreground">{t(body)}</p>
        </section>
      ))}
    </article>
  )
}
