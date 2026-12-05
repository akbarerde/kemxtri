import { postWebAuth as post } from "@workspace/auth-client"

export const authClient = {
  signIn: {
    email: (data: { email: string; password: string; callbackURL: string }) =>
      post("sign-in/email", data),
    social: () => window.location.assign("/api/auth/google"),
  },
  signUp: {
    email: (data: {
      name: string
      email: string
      password: string
      callbackURL: string
    }) => post("sign-up/email", data),
  },
  requestPasswordReset: (data: { email: string; redirectTo: string }) =>
    post("request-password-reset", data),
  sendVerificationEmail: (data: { email: string; callbackURL: string }) =>
    post("send-verification-email", data),
  resetPassword: (data: { newPassword: string; token: string }) =>
    post("reset-password", data),
}

export function safeNext(value: string | undefined) {
  if (!value?.startsWith("/")) return "/account"
  const origin = "http://organizer.local"
  const url = new URL(value, origin)
  return url.origin === origin && !url.pathname.startsWith("//")
    ? url.pathname + url.search + url.hash
    : "/account"
}
