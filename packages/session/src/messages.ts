/**
 * The copy the sign-in pieces show. Each app keeps these keys in its own
 * i18n catalogs (English and Bahasa Indonesia) and passes its translator to
 * `SessionProvider`; this file is the one list of keys and their English.
 */
export const sessionMessages = {
  "session.title": "Sign in to KEMXTRI {app}",
  "session.intro": "Use the account your KEMXTRI team gave you.",
  "session.browserIntro": "Continue in your default browser to sign in.",
  "session.browserLogoutPending": "Finish signing out in your browser.",
  "session.signOutUnconfirmed":
    "The server couldn't confirm sign-out. Try again.",
  "session.retryBrowserLogout": "Open browser to sign out",
  "session.activateAccount":
    "Activate your existing account on the KEMXTRI website first.",
  "session.email": "Email",
  "session.password": "Password",
  "session.signIn": "Sign in",
  "session.signingIn": "Signing in…",
  "session.serverSettings": "Server settings",
  "session.serverUrl": "Server address",
  "session.serverUrlHint": "Only change this if your team tells you to.",
  "session.serverUrlInvalid":
    "Enter a full address that starts with https:// (http:// only for localhost).",
  "session.retry": "Try again",
  "session.unreachable": "Can't reach the server.",
  "session.unreachableHint":
    "Check your internet connection and the server address, then try again.",
  "session.wrongCredentials": "Wrong email or password.",
  "session.notVerified": "This email isn't verified yet.",
  "session.tooMany": "Too many attempts. Wait a minute and try again.",
  "session.failed": "Couldn't sign in. Try again.",
  "session.expired": "Your session ended. Sign in again.",
  "session.update": "Update KEMXTRI {app} to keep working.",
  "session.updateHint":
    "This version is too old for the server. Install the latest KEMXTRI {app}.",
  "session.loading": "Connecting…",
  "error.auth.internalOnly": "This account can't sign in here.",
} as const

export type SessionMessageKey = keyof typeof sessionMessages

/** Translates a session message (the app's translator). */
export type SessionTranslate = (
  key: SessionMessageKey,
  params?: Record<string, string | number>
) => string
