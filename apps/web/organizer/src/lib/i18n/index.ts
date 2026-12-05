import { useMatch } from "@tanstack/react-router"
import { getTranslator } from "./translators"

export function useLanguage() {
  return useMatch({
    from: "/_site",
    shouldThrow: false,
    select: (match) => match.loaderData?.language,
  })
}

export function useT() {
  return getTranslator(useLanguage())
}
