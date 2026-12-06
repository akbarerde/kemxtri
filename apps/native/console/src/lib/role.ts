import { useSession } from "@kemxtri/auth-client/session"

/**
 * Whether the signed-in user is an Owner. Some commands (finance settings,
 * company details, price publishing, users) answer 403 to Staff, so their
 * buttons are not shown to Staff at all.
 */
export function useIsOwner(): boolean {
  return useSession().user?.role === "owner"
}
