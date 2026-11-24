import { useEffect, useRef, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { IconAlertTriangle, IconReplace, IconTrash } from "@tabler/icons-react"
import { toast } from "sonner"
import {
  Alert,
  AlertDescription,
  AlertTitle,
} from "@workspace/ui/components/alert"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import {
  Field,
  FieldDescription,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"
import { cn } from "@workspace/ui/lib/utils"

import { ArtworkDropzone } from "./artwork-dropzone"
import { formatFileSize } from "./file-size"
import { artworkQuery, useImportArtwork, useRemoveArtwork } from "./queries"
import { WristbandPreview } from "./wristband-preview"
import { LockBanner } from "@/features/dataset/lock-banner"
import { dataQuery } from "@/features/dataset/queries"
import { useUpdateWristband, wristbandQuery } from "@/features/projects/queries"
import { formatDate } from "@/lib/format"
import type { ArtworkDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { onPdfDrop, pickPdf } from "@/lib/ipc/files"

const mm = (value: number | null) => (value === null ? "—" : value.toFixed(2))

/** Step 1: import the wristband's artwork and preview it as it will print. */
export function ArtworkStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: artwork } = useSuspenseQuery(artworkQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const importArtwork = useImportArtwork()
  const [hover, setHover] = useState(false)

  // An exported wristband keeps its artwork until it is unlocked.
  const locked = data.locked
  const importing = importArtwork.isPending
  const importPath = (path: string) =>
    importArtwork.mutate({ wristbandId, path })

  // The drop listener lives for the whole page; it reads the latest state
  // through a ref so it never needs to re-register.
  const onDrop = useRef((_path: string) => {})
  const lockedRef = useRef(locked)
  lockedRef.current = locked
  onDrop.current = (path) => {
    if (!importing && !locked) importPath(path)
  }
  useEffect(() => {
    let stop: (() => void) | undefined
    let disposed = false
    onPdfDrop({
      onHover: (over) => setHover(over && !lockedRef.current),
      onDrop: (path) => onDrop.current(path),
    })
      .then((unlisten) => {
        if (disposed) unlisten()
        else stop = unlisten
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
    return () => {
      disposed = true
      stop?.()
    }
  }, [])

  const choose = () => {
    pickPdf()
      .then((path) => {
        if (path) importPath(path)
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <div className="flex flex-col gap-6">
      {locked && <LockBanner wristband={wristband} />}
      {importArtwork.isError && (
        <Alert variant="destructive">
          <IconAlertTriangle />
          <AlertTitle>The artwork was not imported</AlertTitle>
          <AlertDescription>
            {commandErrorMessage(importArtwork.error)}
          </AlertDescription>
        </Alert>
      )}
      {artwork ? (
        <ArtworkDetails
          wristband={wristband}
          locked={locked}
          artwork={artwork}
          hover={hover}
          importing={importing}
          onReplace={choose}
        />
      ) : (
        <ArtworkDropzone
          hover={hover}
          importing={importing}
          onChoose={choose}
        />
      )}
    </div>
  )
}

interface ArtworkDetailsProps {
  wristband: WristbandDto
  locked: boolean
  artwork: ArtworkDto
  hover: boolean
  importing: boolean
  onReplace: () => void
}

function ArtworkDetails({
  wristband,
  locked,
  artwork,
  hover,
  importing,
  onReplace,
}: ArtworkDetailsProps) {
  const details = [
    ["File", artwork.fileName],
    ["Size", formatFileSize(artwork.byteSize)],
    ["Trim box", `${mm(artwork.trimWidthMm)} × ${mm(artwork.trimHeightMm)} mm`],
    ["Imported", formatDate(artwork.importedAtMs)],
  ]

  return (
    <>
      <section
        className={cn(
          "flex flex-col gap-2 rounded-md transition-shadow",
          hover && "ring-2 ring-primary ring-offset-4 ring-offset-background"
        )}
      >
        <WristbandPreview
          wristbandId={wristband.id}
          name={wristband.name}
          revision={`${wristband.updatedAtMs}-${artwork.sha256}`}
          securityCut={wristband.securityCut}
        />
        <p className="text-xs text-muted-foreground">
          {hover
            ? "Drop to replace the artwork."
            : "As it will print. Fields from the data are placed on the canvas."}
        </p>
      </section>
      <SecurityCutField wristband={wristband} locked={locked} />
      <div className="flex flex-wrap items-start justify-between gap-4">
        <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
          {details.map(([label, value]) => (
            <div key={label} className="contents">
              <dt className="text-muted-foreground">{label}</dt>
              <dd className="tabular-nums">{value}</dd>
            </div>
          ))}
        </dl>
        {!locked && (
          <div className="flex gap-2">
            <Button variant="outline" onClick={onReplace} disabled={importing}>
              {importing ? (
                <Spinner data-icon="inline-start" />
              ) : (
                <IconReplace data-icon="inline-start" />
              )}
              Replace
            </Button>
            <RemoveArtworkButton wristband={wristband} disabled={importing} />
          </div>
        )}
      </div>
    </>
  )
}

function RemoveArtworkButton({
  wristband,
  disabled,
}: {
  wristband: WristbandDto
  disabled: boolean
}) {
  const remove = useRemoveArtwork()

  return (
    <AlertDialog>
      <AlertDialogTrigger
        disabled={disabled}
        render={<Button type="button" variant="destructive" />}
      >
        <IconTrash data-icon="inline-start" />
        Remove
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Remove artwork</AlertDialogTitle>
          <AlertDialogDescription>
            Remove the artwork from “{wristband.name}”?
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(wristband.id, {
                onSuccess: () => toast.success("Artwork removed"),
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            Remove
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** Which end carries the closure tab; saved as soon as it changes. */
function SecurityCutField({
  wristband,
  locked,
}: {
  wristband: WristbandDto
  locked: boolean
}) {
  const update = useUpdateWristband()
  const choose = (next: unknown) => {
    if (
      (next !== "left" && next !== "right") ||
      next === wristband.securityCut
    ) {
      return
    }
    update.mutate(
      {
        id: wristband.id,
        input: {
          name: wristband.name,
          description: wristband.description,
          category: wristband.category,
          material: wristband.material,
          quantity: wristband.quantity,
          securityCut: next,
        },
      },
      { onError: (error) => toast.error(commandErrorMessage(error)) }
    )
  }

  return (
    <Field>
      <FieldLabel id="security-cut">Security cut position</FieldLabel>
      <ToggleGroup
        aria-labelledby="security-cut"
        variant="outline"
        disabled={locked || update.isPending}
        value={[wristband.securityCut]}
        onValueChange={(next: Array<unknown>) => choose(next[0])}
      >
        <ToggleGroupItem value="left">Left</ToggleGroupItem>
        <ToggleGroupItem value="right">Right</ToggleGroupItem>
      </ToggleGroup>
      <FieldDescription>
        The end of the artwork that carries the closure tab: the 25 mm zone
        shaded above. It always faces the middle of the sheet.
      </FieldDescription>
    </Field>
  )
}
