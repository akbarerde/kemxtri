// Draft for the user's review.
import { createFileRoute } from "@tanstack/react-router"
import { useT } from "@/lib/i18n"
import { api } from "@/lib/organizer"

export const Route = createFileRoute("/_site/contact")({
  loader: () =>
    api<{ email: string | null; phone: string | null; address: string | null }>(
      "/api/organizer/contact"
    ),
  component: Contact,
})

function Contact() {
  const t = useT()
  const { email, phone, address } = Route.useLoaderData()
  return (
    <article className="flex max-w-prose flex-col gap-4">
      <h1 className="font-heading text-4xl font-semibold">
        {t("site.contact")}
      </h1>
      <p className="text-sm text-muted-foreground">{t("legal.draft")}</p>
      <p>{t("contact.body")}</p>
      {email || phone || address ? (
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2">
          {email && (
            <>
              <dt>{t("contact.email")}</dt>
              <dd>
                <a href={`mailto:${email}`} className="break-all underline">
                  {email}
                </a>
              </dd>
            </>
          )}
          {phone && (
            <>
              <dt>{t("contact.phone")}</dt>
              <dd>{phone}</dd>
            </>
          )}
          {address && (
            <>
              <dt>{t("contact.address")}</dt>
              <dd>{address}</dd>
            </>
          )}
        </dl>
      ) : (
        <p className="text-muted-foreground">{t("contact.empty")}</p>
      )}
    </article>
  )
}
