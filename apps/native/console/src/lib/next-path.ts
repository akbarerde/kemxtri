/** Where a page goes after sign-in; only paths inside the app count. */
export function safeNext(value: unknown): string | undefined {
  return typeof value === "string" &&
    value.startsWith("/") &&
    !value.startsWith("//") &&
    !value.startsWith("/sign-in")
    ? value
    : undefined
}
