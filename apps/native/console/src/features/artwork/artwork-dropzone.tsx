import { IconPhoto } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"
import { Spinner } from "@workspace/ui/components/spinner"
import { cn } from "@workspace/ui/lib/utils"
import { useT } from "@/lib/i18n"

interface ArtworkDropzoneProps {
  /** An artwork file is being dragged over the window. */
  hover: boolean
  importing: boolean
  onChoose: () => void
}

/** The empty Artwork tab: drop a PDF, PNG or JPG anywhere or choose one. */
export function ArtworkDropzone({
  hover,
  importing,
  onChoose,
}: ArtworkDropzoneProps) {
  const t = useT()

  return (
    <Empty
      className={cn(
        "border border-dashed transition-colors",
        hover && "border-primary bg-primary/5"
      )}
    >
      <EmptyHeader>
        <EmptyMedia variant="icon">
          {importing ? <Spinner /> : <IconPhoto />}
        </EmptyMedia>
        <EmptyTitle>{t("artwork.dropHere")}</EmptyTitle>
        <EmptyDescription>{t("artwork.dropHint")}</EmptyDescription>
      </EmptyHeader>
      <EmptyContent>
        <Button onClick={onChoose} disabled={importing}>
          {t("artwork.chooseFile")}
        </Button>
      </EmptyContent>
    </Empty>
  )
}
