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
import { SHARP_DPI, describePlacement, dpiOf, place } from "./placement"
import { PlacementDialog, naturalSize } from "./placement-dialog"
import {
  artworkQuery,
  useImportArtwork,
  useRemoveArtwork,
  useSetArtworkFit,
} from "./queries"
import type { Artwork } from "./queries"
import { WristbandPreview } from "./wristband-preview"
import { LockBanner } from "@/features/dataset/lock-banner"
import { dataQuery } from "@/features/dataset/queries"
import { useUpdateWristband, wristbandQuery } from "@/features/projects/queries"
import { formatDate } from "@/lib/format"
import { commands } from "@/lib/ipc/bindings"
import type {
  ArtworkFileDto_Serialize,
  ArtworkFitDto,
  WristbandDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { onArtworkDrop, pickArtwork } from "@/lib/ipc/files"

const KIND_LABELS = { pdf: "PDF", png: "PNG", jpeg: "JPG" } as const

interface Placing {
  path: string
  file: ArtworkFileDto_Serialize
}

/** The Artwork tab: import the artwork and preview it as it will print. */
export function ArtworkStep({ wristbandId }: { wristbandId: string }) {
  const { data: wristband } = useSuspenseQuery(wristbandQuery(wristbandId))
  const { data: artwork } = useSuspenseQuery(artworkQuery(wristbandId))
  const { data } = useSuspenseQuery(dataQuery(wristbandId))
  const importArtwork = useImportArtwork()
  const [hover, setHover] = useState(false)
  const [checking, setChecking] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const [placing, setPlacing] = useState<Placing | null>(null)

  // An exported wristband keeps its artwork until it is unlocked.
  const locked = data.locked
  const importing = importArtwork.isPending || checking

  const importPath = (path: string, fit: ArtworkFitDto | null) => {
    setFailure(null)
    importArtwork.mutate(
      { wristbandId, path, fit },
      {
        onSuccess: () => setPlacing(null),
        onError: (error) => {
          setPlacing(null)
          setFailure(error)
        },
      }
    )
  }

  // Exact artwork imports at once; any other size asks Fill or Fit first.
  const start = (path: string) => {
    setFailure(null)
    setChecking(true)
    commands
      .inspectArtworkFile(path)
      .then((file) => {
        if (file.exact) importPath(path, null)
        else setPlacing({ path, file })
      })
      .catch((error: unknown) => setFailure(error))
      .finally(() => setChecking(false))
  }

  // The drop listener lives for the whole page; it reads the latest state
  // through a ref so it never needs to re-register.
  const onDrop = useRef((_path: string) => {})
  const lockedRef = useRef(locked)
  lockedRef.current = locked
  onDrop.current = (path) => {
    if (!importing && !locked && placing === null) start(path)
  }
  useEffect(() => {
    let stop: (() => void) | undefined
    let disposed = false
    onArtworkDrop({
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
    pickArtwork()
      .then((path) => {
        if (path) start(path)
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <div className="flex flex-col gap-6">
      {locked && <LockBanner wristband={wristband} />}
      {failure !== null && (
        <Alert variant="destructive">
          <IconAlertTriangle />
          <AlertTitle>The artwork was not imported</AlertTitle>
          <AlertDescription>{commandErrorMessage(failure)}</AlertDescription>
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
      {placing && (
        <PlacementDialog
          file={placing.file}
          importing={importArtwork.isPending}
          onImport={(fit) => importPath(placing.path, fit)}
          onCancel={() => setPlacing(null)}
        />
      )}
    </div>
  )
}

interface ArtworkDetailsProps {
  wristband: WristbandDto
  locked: boolean
  artwork: Artwork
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
  const size = naturalSize(artwork)
  const placed = place(size.width, size.height, artwork.fit)
  const dpi =
    artwork.widthPx !== null ? dpiOf(artwork.widthPx, placed.widthMm) : null
  const details: Array<[string, string]> = [
    ["File", artwork.fileName],
    ["Type", KIND_LABELS[artwork.kind]],
    ["File size", formatFileSize(artwork.byteSize)],
    [artwork.kind === "pdf" ? "Trim box" : "Pixels", size.label],
    ...(dpi !== null
      ? [["Resolution", `${Math.round(dpi)} dpi`] as [string, string]]
      : []),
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
          revision={`${wristband.updatedAtMs}-${artwork.sha256}-${artwork.fit}`}
          securityCut={wristband.securityCut}
        />
        <p className="text-xs text-muted-foreground">
          {hover
            ? "Drop to replace the artwork."
            : "As it will print. Fields from the data are placed on the canvas."}
        </p>
      </section>
      {dpi !== null && Math.round(dpi) < SHARP_DPI && (
        <Alert>
          <IconAlertTriangle />
          <AlertTitle>Low resolution</AlertTitle>
          <AlertDescription>
            At {placed.widthMm.toFixed(1)} mm wide this image prints at{" "}
            {Math.round(dpi)} dpi. 300 dpi or more prints sharp.
          </AlertDescription>
        </Alert>
      )}
      <div className="grid gap-6 md:grid-cols-2">
        {artwork.fit !== "exact" && (
          <FitField
            artwork={artwork}
            locked={locked}
            placementText={describePlacement(placed, artwork.fit)}
          />
        )}
        <SecurityCutField wristband={wristband} locked={locked} />
      </div>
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

/** Fill or Fit for artwork that is not 225 × 20 mm; saved at once. */
function FitField({
  artwork,
  locked,
  placementText,
}: {
  artwork: Artwork
  locked: boolean
  placementText: string
}) {
  const setFit = useSetArtworkFit()
  return (
    <Field>
      <FieldLabel id="artwork-fit">Placement</FieldLabel>
      <ToggleGroup
        aria-labelledby="artwork-fit"
        variant="outline"
        disabled={locked || setFit.isPending}
        value={[artwork.fit]}
        onValueChange={(next: Array<unknown>) => {
          const fit = next[0]
          if ((fit === "fill" || fit === "fit") && fit !== artwork.fit) {
            setFit.mutate(
              { wristbandId: artwork.wristbandId, fit },
              { onError: (error) => toast.error(commandErrorMessage(error)) }
            )
          }
        }}
      >
        <ToggleGroupItem value="fill">Fill</ToggleGroupItem>
        <ToggleGroupItem value="fit">Fit</ToggleGroupItem>
      </ToggleGroup>
      <FieldDescription className="tabular-nums">
        {placementText} The artwork is not 225 × 20 mm.
      </FieldDescription>
    </Field>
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
