import { createFileRoute, Link, redirect } from "@tanstack/react-router"
import { z } from "zod"
import { AuthForm, AuthPage } from "@/components/auth-form"
import { OidcSignIn } from "@kemxtri/auth-client/session/web"
import { useLanguage, useT } from "@/lib/i18n"
import { safeNext } from "@/lib/auth-client"
import { getAuthOptions, getSession } from "@/lib/organizer"

export const Route = createFileRoute("/_site/sign-in")({
  validateSearch: z.object({
    next: z.string().optional().catch(undefined),
    error: z.string().optional().catch(undefined),
    oidcError: z.string().optional().catch(undefined),
    oidcDesktop: z.literal("ready").optional().catch(undefined),
    reset: z.boolean().optional().catch(undefined),
  }),
  // A person who is already signed in has nothing to fix here: an old callback
  // link (`oidcError`) or a bookmark goes on to where they were headed.
  beforeLoad: async ({ search }) => {
    const session = await getSession().catch(() => null)
    if (session && !search.oidcDesktop && !search.reset) {
      throw redirect({ href: safeNext(search.next) })
    }
  },
  loader: () => getAuthOptions(),
  component: SignIn,
})

function SignIn() {
  const t = useT()
  const language = useLanguage()
  const { google, oidc } = Route.useLoaderData()
  const { next, error, oidcError, oidcDesktop, reset } = Route.useSearch()
  if (oidc && oidcDesktop) {
    return (
      <AuthPage title="site.signIn">
        <p role="status">{t("auth.desktopReady")}</p>
      </AuthPage>
    )
  }
  if (oidc) {
    return (
      <AuthPage title="site.signIn">
        {reset && (
          <p role="status" className="text-sm">
            {t("auth.passwordChangedOidc")}
          </p>
        )}
        <OidcSignIn
          google={google}
          language={language}
          failed={Boolean(oidcError)}
          showActivation={reset}
          next={next ? safeNext(next) : undefined}
        />
      </AuthPage>
    )
  }
  return (
    <AuthPage title="site.signIn">
      {reset && (
        <p role="status" className="text-sm">
          {t("auth.passwordChanged")}
        </p>
      )}
      <AuthForm
        mode="signIn"
        next={next}
        google={google}
        initialError={error ? "auth.googleError" : undefined}
      />
      <div className="flex flex-wrap justify-between gap-3 text-sm underline underline-offset-4">
        <Link to="/forgot-password">{t("auth.forgot")}</Link>
        <Link to="/sign-up">{t("site.signUp")}</Link>
      </div>
    </AuthPage>
  )
}
