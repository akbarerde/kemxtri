import { useLoaderData } from "@tanstack/react-router"
import { getTranslator } from "./translators"

export function useT() {
  return getTranslator(
    useLoaderData({ from: "__root__", select: (data) => data.language })
  )
}
