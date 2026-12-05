import { createFileRoute, Link } from "@tanstack/react-router"
import { z } from "zod"
import { buttonVariants } from "@workspace/ui/components/button"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { useT } from "@/lib/i18n"
import { getSession } from "@/lib/organizer"

export const Route = createFileRoute("/_site/verify-email")({
  validateSearch: z.object({
    error: z.string().optional().catch(undefined),
    verified: z.boolean().optional().catch(undefined),
  }),
  loader: async () => ({ signedIn: !!(await getSession()) }),
  component: VerifyEmail,
})

function VerifyEmail() {
  const t = useT()
  const { signedIn } = Route.useLoaderData()
  const { error, verified } = Route.useSearch()
  if ((signedIn || verified) && !error) {
    return (
      <AuthPage title="auth.verify" description="auth.verified">
        {signedIn ? (
          <Link to="/account" className={buttonVariants()}>
            {t("account.title")}
          </Link>
        ) : (
          <Link to="/sign-in" className={buttonVariants()}>
            {t("site.signIn")}
          </Link>
        )}
      </AuthPage>
    )
  }
  return (
    <AuthPage title="auth.verify" description="auth.verifyHelp">
      <AuthForm
        mode="verify"
        initialError={error ? "auth.invalidLink" : undefined}
      />
      <Link to="/sign-in" className="text-sm underline underline-offset-4">
        {t("site.signIn")}
      </Link>
    </AuthPage>
  )
}
