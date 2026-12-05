import { createFileRoute, Link } from "@tanstack/react-router"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/forgot-password")({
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
