import { createFileRoute, Link, redirect } from "@tanstack/react-router"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { useT } from "@/lib/i18n"
import { getAuthOptions } from "@/lib/organizer"

export const Route = createFileRoute("/_site/sign-up")({
  loader: async () => {
    const options = await getAuthOptions()
    if (options.oidc) throw redirect({ to: "/sign-in" })
    return options
  },
  component: SignUp,
})

function SignUp() {
  const t = useT()
  const { google } = Route.useLoaderData()
  return (
    <AuthPage title="site.signUp">
      <AuthForm mode="signUp" google={google} />
      <Link to="/sign-in" className="text-sm underline underline-offset-4">
        {t("site.signIn")}
      </Link>
    </AuthPage>
  )
}
