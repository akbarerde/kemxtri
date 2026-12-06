import { createFileRoute, notFound } from "@tanstack/react-router"
import { DesignEditor } from "@/components/design-editor"
import { getDesignFixture, renderDesignFixture } from "@/lib/design-proof"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/design-preview")({
  beforeLoad: () => {
    if (!import.meta.env.DEV) throw notFound()
  },
  loader: getDesignFixture,
  component: DesignPreview,
})

function DesignPreview() {
  const draft = Route.useLoaderData()
  const t = useT()
  return (
    <section className="mx-auto flex max-w-3xl flex-col gap-6">
      <header className="flex flex-col gap-2">
        <h1 className="font-heading text-4xl font-semibold">
          {t("design.title")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("design.fixture")}</p>
      </header>
      {draft ? (
        <DesignEditor draft={draft} render={renderDesignFixture} />
      ) : (
        <p role="status">{t("design.unavailable")}</p>
      )}
    </section>
  )
}
