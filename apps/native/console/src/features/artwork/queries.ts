import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"

export const artworkQuery = (wristbandId: string) =>
  queryOptions({
    queryKey: ["artwork", wristbandId],
    queryFn: () => commands.getArtwork(wristbandId),
  })

/**
 * The rendered preview. `revision` changes whenever the wristband's settings
 * or artwork change, so a preview is never shown for a stale state.
 */
export const previewQuery = (
  wristbandId: string,
  widthPx: number,
  revision: string
) =>
  queryOptions({
    queryKey: ["preview", wristbandId, widthPx, revision],
    queryFn: () => commands.wristbandPreview(wristbandId, widthPx),
    staleTime: Infinity,
  })

export function useImportArtwork() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: ({
      wristbandId,
      path,
    }: {
      wristbandId: string
      path: string
    }) => commands.importArtwork(wristbandId, path),
    onSuccess: (artwork) => {
      queryClient.setQueryData(
        artworkQuery(artwork.wristbandId).queryKey,
        artwork
      )
      void queryClient.invalidateQueries({
        queryKey: ["preview", artwork.wristbandId],
      })
    },
  })
}

export function useRemoveArtwork() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (wristbandId: string) => commands.removeArtwork(wristbandId),
    onSuccess: (_, wristbandId) => {
      queryClient.setQueryData(artworkQuery(wristbandId).queryKey, null)
      void queryClient.invalidateQueries({
        queryKey: ["preview", wristbandId],
      })
    },
  })
}
