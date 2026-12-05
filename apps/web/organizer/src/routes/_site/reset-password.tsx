import { createFileRoute, Link } from "@tanstack/react-router"
import { z } from "zod"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { useT } from "@/lib/i18n"

export const Route = createFileRoute("/_site/reset-password")({
  validateSearch: z.object({
    token: z.string().optional().catch(undefined),
    error: z.string().optional().catch(undefined),
  }),
  component: ResetPassword,
})

function ResetPassword() {
  const t = useT()
  const { token, error } = Route.useSearch()
  return (
    <AuthPage title="auth.forgotTitle">
      {token && !error ? (
        <AuthForm mode="reset" token={token} />
      ) : (
        <>
          <p role="alert" className="text-sm text-destructive">
            {t("auth.invalidResetLink")}
          </p>
          <Link
            to="/forgot-password"
            className="text-sm underline underline-offset-4"
          >
            {t("auth.sendReset")}
          </Link>
        </>
      )}
    </AuthPage>
  )
}
