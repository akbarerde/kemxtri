import { useEffect, useRef, useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import {
  IconAlertTriangle,
  IconInfoCircle,
  IconReplace,
  IconTrash,
} from "@tabler/icons-react"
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
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@workspace/ui/components/dialog"
import {
  Field,
  FieldDescription,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@workspace/ui/components/tooltip"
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
import { translate, useT } from "@/lib/i18n"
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
  const t = useT()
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
          <AlertTitle>{t("artwork.notImported")}</AlertTitle>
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
  const t = useT()
  const size = naturalSize(artwork, t)
  const placed = place(size.width, size.height, artwork.fit)
  const dpi =
    artwork.widthPx !== null ? dpiOf(artwork.widthPx, placed.widthMm) : null
  const details: Array<[string, string]> = [
    [t("artwork.file"), artwork.fileName],
    [t("artwork.type"), KIND_LABELS[artwork.kind]],
    [t("artwork.fileSize"), formatFileSize(artwork.byteSize, t)],
    [
      artwork.kind === "pdf" ? t("artwork.trimBox") : t("artwork.pixels"),
      size.label,
    ],
    ...(dpi !== null
      ? [
          [
            t("artwork.resolution"),
            t("artwork.dpi", { dpi: Math.round(dpi) }),
          ] as [string, string],
        ]
      : []),
    [t("artwork.imported"), t.date(artwork.importedAtMs)],
  ]

  return (
    <>
      <section className="flex flex-col gap-4">
        <figure className="flex flex-col gap-3">
          <div
            className={cn(
              "relative rounded-sm transition-shadow",
              hover &&
                "ring-2 ring-primary ring-offset-4 ring-offset-background"
            )}
          >
            <WristbandPreview
              wristbandId={wristband.id}
              name={wristband.name}
              revision={`${wristband.updatedAtMs}-${artwork.sha256}-${artwork.fit}`}
              securityCut={wristband.securityCut}
            />
            <Dialog>
              <DialogTrigger
                render={
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    className="absolute top-1.5 right-1.5 text-white hover:bg-transparent hover:text-white dark:hover:bg-transparent"
                  />
                }
                aria-label={t("artwork.fileDetails")}
                title={t("artwork.fileDetails")}
              >
                <IconInfoCircle
                  aria-hidden
                  className="drop-shadow-sm drop-shadow-black"
                />
              </DialogTrigger>
              <DialogContent>
                <DialogHeader>
                  <DialogTitle>{t("artwork.fileDetails")}</DialogTitle>
                </DialogHeader>
                <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 text-sm">
                  {details.map(([label, value]) => (
                    <div key={label} className="contents">
                      <dt className="text-muted-foreground">{label}</dt>
                      <dd className="wrap-anywhere tabular-nums">{value}</dd>
                    </div>
                  ))}
                </dl>
              </DialogContent>
            </Dialog>
          </div>
          {hover && !locked && (
            <figcaption className="text-sm text-muted-foreground">
              {t("artwork.dropToReplace")}
            </figcaption>
          )}
        </figure>
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex min-w-0 flex-1 basis-48 flex-col gap-4">
            <SecurityCutField wristband={wristband} locked={locked} />
            {artwork.fit !== "exact" && (
              <FitField
                artwork={artwork}
                locked={locked}
                placementText={describePlacement(placed, artwork.fit, t)}
              />
            )}
          </div>
          {!locked && (
            <div className="ml-auto flex flex-wrap items-center justify-end gap-2">
              <Button
                variant="outline"
                disabled={importing}
                onClick={onReplace}
              >
                {importing ? (
                  <Spinner data-icon="inline-start" />
                ) : (
                  <IconReplace data-icon="inline-start" />
                )}
                {t("artwork.replace")}
              </Button>
              <RemoveArtworkButton wristband={wristband} disabled={importing} />
            </div>
          )}
        </div>
      </section>
      {dpi !== null && Math.round(dpi) < SHARP_DPI && (
        <Alert>
          <IconAlertTriangle />
          <AlertTitle>{t("artwork.lowResolution")}</AlertTitle>
          <AlertDescription>
            {t("artwork.lowResolutionText", {
              mm: t.fixed(placed.widthMm),
              dpi: Math.round(dpi),
            })}
          </AlertDescription>
        </Alert>
      )}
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
  const t = useT()
  return (
    <Field>
      <FieldLabel id="artwork-fit">{t("artwork.placement")}</FieldLabel>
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
        <ToggleGroupItem value="fill">{t("artwork.fill")}</ToggleGroupItem>
        <ToggleGroupItem value="fit">{t("artwork.fit")}</ToggleGroupItem>
      </ToggleGroup>
      <FieldDescription className="tabular-nums">
        {t("artwork.notExact", { placement: placementText })}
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
  const t = useT()

  return (
    <AlertDialog>
      <Tooltip>
        <TooltipTrigger
          aria-label={t("artwork.remove")}
          render={
            <AlertDialogTrigger
              disabled={disabled}
              render={
                <Button type="button" variant="destructive" size="icon" />
              }
            />
          }
        >
          <IconTrash aria-hidden />
        </TooltipTrigger>
        <TooltipContent>{t("artwork.remove")}</TooltipContent>
      </Tooltip>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{t("artwork.removeTitle")}</AlertDialogTitle>
          <AlertDialogDescription>
            {t("artwork.removeQuestion", { name: wristband.name })}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() =>
              remove.mutate(wristband.id, {
                onSuccess: () => toast.success(translate("artwork.removed")),
                onError: (error) => toast.error(commandErrorMessage(error)),
              })
            }
          >
            {t("artwork.remove")}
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
  const t = useT()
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
    <ToggleGroup
      aria-label={t("artwork.securityCutPosition")}
      size="sm"
      spacing={0}
      className="rounded-lg border bg-muted/25"
      disabled={locked || update.isPending}
      value={[wristband.securityCut]}
      onValueChange={(next: Array<unknown>) => choose(next[0])}
    >
      {(["left", "right"] as const).map((side) => (
        <ToggleGroupItem
          key={side}
          value={side}
          className="relative w-[4.75rem] text-xs text-muted-foreground aria-pressed:bg-primary/10 aria-pressed:text-foreground"
        >
          <span
            aria-hidden
            className={cn(
              "absolute h-3 w-1 rounded-full bg-muted-foreground/45 group-aria-pressed/toggle:bg-primary",
              side === "left" ? "left-2" : "right-2"
            )}
          />
          {t(`common.${side}`)}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
