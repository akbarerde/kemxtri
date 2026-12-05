import { createFileRoute, Link, redirect } from "@tanstack/react-router"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { useT } from "@/lib/i18n"
import { getAuthOptions } from "@/lib/organizer"

export const Route = createFileRoute("/_site/forgot-password")({
  loader: async () => {
    if ((await getAuthOptions()).oidc) throw redirect({ to: "/sign-in" })
  },
  component: ForgotPassword,
})

function ForgotPassword() {
  const t = useT()
  return (
    <AuthPage title="auth.forgotTitle" description="auth.forgotHelp">
      <AuthForm mode="forgot" />
      <Link to="/sign-in" className="text-sm underline underline-offset-4">
        {t("site.signIn")}
      </Link>
    </AuthPage>
  )
}
