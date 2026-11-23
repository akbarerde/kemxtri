import { IconFileTypePdf } from "@tabler/icons-react"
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

interface ArtworkDropzoneProps {
  /** A PDF is being dragged over the window. */
  hover: boolean
  importing: boolean
  onChoose: () => void
}

/** The empty Artwork step: drop a PDF anywhere or choose one. */
export function ArtworkDropzone({
  hover,
  importing,
  onChoose,
}: ArtworkDropzoneProps) {
  return (
    <Empty
      className={cn(
        "border border-dashed transition-colors",
        hover && "border-primary bg-primary/5"
      )}
    >
      <EmptyHeader>
        <EmptyMedia variant="icon">
          {importing ? <Spinner /> : <IconFileTypePdf />}
        </EmptyMedia>
        <EmptyTitle>Drop the artwork PDF here</EmptyTitle>
        <EmptyDescription>
          One page · 225 × 20 mm trim box · up to 50 MB
        </EmptyDescription>
      </EmptyHeader>
      <EmptyContent>
        <Button onClick={onChoose} disabled={importing}>
          Choose file
        </Button>
      </EmptyContent>
    </Empty>
  )
}
