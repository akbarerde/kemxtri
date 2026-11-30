import { sessionMessages } from "@workspace/session"

/** Sign-in (shared copy from `@workspace/session`) and the user menu. */
export const session = {
  ...sessionMessages,
  "user.menu": "Account menu",
  "user.signOut": "Sign out",
  "user.role.owner": "Owner",
  "user.role.staff": "Staff",
  "user.signedInAs": "Signed in as {email}",
  "user.offline": "Last data loaded; the server isn't reachable.",
} as const
