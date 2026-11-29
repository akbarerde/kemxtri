import { useMatch } from "@tanstack/react-router"
import { getTranslator } from "./translators"

export function useT() {
  // loaderData is missing when the root loader failed; the error page still renders.
  return getTranslator(
    useMatch({
      from: "__root__",
      select: (match) => match.loaderData?.language,
    })
  )
}
