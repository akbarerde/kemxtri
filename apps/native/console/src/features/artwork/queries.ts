import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query"

import { commands } from "@/lib/ipc/bindings"
import type { ArtworkDto_Serialize, ArtworkFitDto } from "@/lib/ipc/bindings"

/** A wristband's artwork, as the commands return it. */
export type Artwork = ArtworkDto_Serialize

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

function useOnArtworkChange() {
  const queryClient = useQueryClient()
  return (artwork: Artwork) => {
    queryClient.setQueryData(
      artworkQuery(artwork.wristbandId).queryKey,
      artwork
    )
    void queryClient.invalidateQueries({
      queryKey: ["preview", artwork.wristbandId],
    })
  }
}

export function useImportArtwork() {
  const onSuccess = useOnArtworkChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      path,
      fit,
    }: {
      wristbandId: string
      path: string
      /** Required when the artwork is not 225 × 20 mm. */
      fit: ArtworkFitDto | null
    }) => commands.importArtwork(wristbandId, path, fit),
    onSuccess,
  })
}

export function useSetArtworkFit() {
  const onSuccess = useOnArtworkChange()
  return useMutation({
    mutationFn: ({
      wristbandId,
      fit,
    }: {
      wristbandId: string
      fit: ArtworkFitDto
    }) => commands.setArtworkFit(wristbandId, fit),
    onSuccess,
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
