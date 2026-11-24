import { useState } from "react"
import {
  IconFileSpreadsheet,
  IconKeyboard,
  IconRefresh,
  IconSparkles,
} from "@tabler/icons-react"
import { toast } from "sonner"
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
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
} from "@workspace/ui/components/field"
import { Input } from "@workspace/ui/components/input"
import { Spinner } from "@workspace/ui/components/spinner"
import {
  ToggleGroup,
  ToggleGroupItem,
} from "@workspace/ui/components/toggle-group"

import { ImportCodesDialog } from "./import-codes-dialog"
import type { ImportTarget } from "./import-codes-dialog"
import { QR_TEXT_MAX, checkQrFormat, upperCode } from "./limits"
import { useGenerateQrCodes } from "./queries"
import type { Dataset } from "./queries"
import { formatQuantity } from "@/features/projects/quantity"
import type {
  QrCharsetDto,
  QrFormatDto,
  QrSourceDto,
  WristbandDto,
} from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"
import { pickCodeTable } from "@/lib/ipc/files"

const ID = "qr"

const SOURCE_LABELS: Record<QrSourceDto, string> = {
  generated: "Generated",
  imported: "Imported",
  manual: "Typed in",
}

const CHARSETS: Array<[QrCharsetDto, string]> = [
  ["hex", "Hex"],
  ["digits", "Digits"],
  ["alphanumeric", "Letters and digits"],
]

interface QrCodesCardProps {
  wristband: WristbandDto
  dataset: Dataset
}

/** Where the QR codes come from: generated, imported or typed in. */
export function QrCodesCard({ wristband, dataset }: QrCodesCardProps) {
  const [mode, setMode] = useState<QrSourceDto>(dataset.qrSource ?? "generated")
  const [target, setTarget] = useState<ImportTarget | null>(null)
  const count = dataset.qrCount
  const quantity = wristband.quantity
  const status =
    count === 0
      ? "No codes yet."
      : `${formatQuantity(count)} of ${formatQuantity(quantity)} codes · ${
          SOURCE_LABELS[dataset.qrSource ?? "generated"]
        }`

  const chooseFile = () => {
    pickCodeTable()
      .then((path) => {
        if (path) setTarget({ kind: "file", path })
      })
      .catch((error: unknown) => toast.error(commandErrorMessage(error)))
  }

  return (
    <Card>
      <CardHeader>
        <CardTitle>QR codes</CardTitle>
        <CardDescription className="tabular-nums">{status}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-6">
        <ToggleGroup
          aria-label="Where the codes come from"
          variant="outline"
          value={[mode]}
          onValueChange={(next: Array<unknown>) => {
            const value = next[0]
            if (
              value === "generated" ||
              value === "imported" ||
              value === "manual"
            ) {
              setMode(value)
            }
          }}
        >
          <ToggleGroupItem value="generated">Generate</ToggleGroupItem>
          <ToggleGroupItem value="imported">Import</ToggleGroupItem>
          <ToggleGroupItem value="manual">Type in</ToggleGroupItem>
        </ToggleGroup>

        {mode === "generated" ? (
          <GenerateForm wristband={wristband} dataset={dataset} />
        ) : mode === "imported" ? (
          <p className="text-sm text-muted-foreground">
            Import the codes from a column of a CSV file or a spreadsheet, for
            example a client&apos;s ticket list. The number of codes sets the
            quantity.
          </p>
        ) : (
          <p className="text-sm text-muted-foreground">
            Type or paste codes, one per line. The number of codes sets the
            quantity.
          </p>
        )}
      </CardContent>
      {mode !== "generated" && (
        <CardFooter>
          {mode === "imported" ? (
            <Button variant="outline" onClick={chooseFile}>
              <IconFileSpreadsheet data-icon="inline-start" />
              Choose file…
            </Button>
          ) : (
            <Button
              variant="outline"
              onClick={() => setTarget({ kind: "typed" })}
            >
              <IconKeyboard data-icon="inline-start" />
              Type or paste codes…
            </Button>
          )}
        </CardFooter>
      )}
      {target && (
        <ImportCodesDialog
          wristband={wristband}
          dataset={dataset}
          target={target}
          onClose={() => setTarget(null)}
        />
      )}
    </Card>
  )
}

function GenerateForm({ wristband, dataset }: QrCodesCardProps) {
  const [format, setFormat] = useState<QrFormatDto>(dataset.qrFormat)
  const [lengthText, setLengthText] = useState(String(dataset.qrFormat.length))
  const generate = useGenerateQrCodes()
  const quantity = wristband.quantity
  const check = checkQrFormat(format, quantity)
  const regenerate = dataset.qrSource === "generated" && dataset.qrCount > 0
  const locked = dataset.locked

  const run = () =>
    generate.mutate(
      { wristbandId: wristband.id, format },
      {
        onSuccess: (next) =>
          toast.success(`${formatQuantity(next.qrCount)} QR codes generated`),
        onError: (error) => toast.error(commandErrorMessage(error)),
      }
    )

  return (
    <FieldGroup>
      <Field data-invalid={check.error !== null}>
        <FieldLabel htmlFor={`${ID}-prefix`}>Prefix</FieldLabel>
        <Input
          id={`${ID}-prefix`}
          value={format.prefix}
          disabled={locked}
          className="font-mono uppercase"
          autoComplete="off"
          spellCheck={false}
          onChange={(event) =>
            setFormat({ ...format, prefix: upperCode(event.target.value) })
          }
        />
      </Field>
      <Field>
        <FieldLabel id={`${ID}-charset`}>Random part</FieldLabel>
        <ToggleGroup
          aria-labelledby={`${ID}-charset`}
          variant="outline"
          disabled={locked}
          value={[format.charset]}
          onValueChange={(next: Array<unknown>) => {
            const value = CHARSETS.find(([key]) => key === next[0])
            if (value) setFormat({ ...format, charset: value[0] })
          }}
        >
          {CHARSETS.map(([value, label]) => (
            <ToggleGroupItem key={value} value={value}>
              {label}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </Field>
      <Field>
        <FieldLabel htmlFor={`${ID}-length`}>Random characters</FieldLabel>
        <Input
          id={`${ID}-length`}
          value={lengthText}
          disabled={locked}
          inputMode="numeric"
          className="w-24 tabular-nums"
          autoComplete="off"
          onChange={(event) => {
            const text = event.target.value.replace(/\D/g, "")
            setLengthText(text)
            setFormat({ ...format, length: text === "" ? 0 : Number(text) })
          }}
        />
      </Field>
      <Field data-invalid={check.error !== null}>
        <FieldDescription className="flex items-baseline justify-between gap-4">
          <span className="font-mono text-foreground">{check.example}</span>
          <span className="tabular-nums">
            {check.length}/{QR_TEXT_MAX}
          </span>
        </FieldDescription>
        {check.error && <FieldError>{check.error}</FieldError>}
      </Field>
      {!locked && (
        <div>
          {regenerate ? (
            <AlertDialog>
              <AlertDialogTrigger
                disabled={check.error !== null || generate.isPending}
                render={<Button variant="outline" />}
              >
                {generate.isPending ? (
                  <Spinner data-icon="inline-start" />
                ) : (
                  <IconRefresh data-icon="inline-start" />
                )}
                Regenerate
              </AlertDialogTrigger>
              <AlertDialogContent>
                <AlertDialogHeader>
                  <AlertDialogTitle>Regenerate the QR codes?</AlertDialogTitle>
                  <AlertDialogDescription>
                    The current {formatQuantity(dataset.qrCount)} codes will be
                    retired and never used again.
                  </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                  <AlertDialogCancel>Cancel</AlertDialogCancel>
                  <AlertDialogAction onClick={run}>
                    Regenerate
                  </AlertDialogAction>
                </AlertDialogFooter>
              </AlertDialogContent>
            </AlertDialog>
          ) : (
            <Button
              onClick={run}
              disabled={check.error !== null || generate.isPending}
            >
              {generate.isPending ? (
                <Spinner data-icon="inline-start" />
              ) : (
                <IconSparkles data-icon="inline-start" />
              )}
              Generate {formatQuantity(quantity)} codes
            </Button>
          )}
        </div>
      )}
    </FieldGroup>
  )
}
