import { sessionMessages } from "@kemxtri/auth-client/session"

/** Sign-in (shared copy from `@kemxtri/auth-client/session`) and the user menu. */
export const session = {
  ...sessionMessages,
  "user.menu": "Account menu",
  "user.signOut": "Sign out",
  "user.role.owner": "Owner",
  "user.role.staff": "Staff",
  "offline.banner":
    "Offline — changes are paused. You're seeing the last data loaded.",
  "conflict.reload": "Reload",
} as const
