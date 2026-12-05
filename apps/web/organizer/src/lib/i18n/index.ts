import { useMatch } from "@tanstack/react-router"
import { getTranslator } from "./translators"

export function useT() {
  return getTranslator(
    useMatch({
      from: "/_site",
      shouldThrow: false,
      select: (match) => match.loaderData?.language,
    })
  )
}
