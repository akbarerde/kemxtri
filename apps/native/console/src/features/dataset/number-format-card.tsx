import { useState } from "react"
import { toast } from "sonner"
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

import { NUMBER_TEXT_MAX, checkNumberFormat, upperCode } from "./limits"
import { useSetNumberFormat } from "./queries"
import type { Dataset } from "./queries"
import type { NumberFormatDto, WristbandDto } from "@/lib/ipc/bindings"
import { commandErrorMessage } from "@/lib/ipc/errors"

const ID = "numbers"

const digitsOnly = (text: string) => text.replace(/\D/g, "")

interface NumberFormatCardProps {
  wristband: WristbandDto
  dataset: Dataset
}

/** The sequential numbers: prefix, digits and the first number. */
export function NumberFormatCard({
  wristband,
  dataset,
}: NumberFormatCardProps) {
  const saved = dataset.numberFormat
  const [prefix, setPrefix] = useState(saved.prefix)
  const [digits, setDigits] = useState(String(saved.digits))
  const [start, setStart] = useState(String(saved.start))
  const save = useSetNumberFormat()
  const format: NumberFormatDto = {
    prefix,
    digits: digits === "" ? 0 : Number(digits),
    start: start === "" ? -1 : Number(start),
  }
  const check = checkNumberFormat(format, wristband.quantity)
  const changed =
    format.prefix !== saved.prefix ||
    format.digits !== saved.digits ||
    format.start !== saved.start
  const locked = dataset.locked

  return (
    <Card>
      <CardHeader>
        <CardTitle>Sequential numbers</CardTitle>
        <CardDescription>
          Printed along the number panel of each wristband.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor={`${ID}-prefix`}>Prefix</FieldLabel>
            <Input
              id={`${ID}-prefix`}
              value={prefix}
              disabled={locked}
              className="font-mono uppercase"
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => setPrefix(upperCode(event.target.value))}
            />
          </Field>
          <div className="flex gap-4">
            <Field>
              <FieldLabel htmlFor={`${ID}-digits`}>Digits</FieldLabel>
              <Input
                id={`${ID}-digits`}
                value={digits}
                disabled={locked}
                inputMode="numeric"
                className="w-24 tabular-nums"
                autoComplete="off"
                onChange={(event) => setDigits(digitsOnly(event.target.value))}
              />
            </Field>
            <Field>
              <FieldLabel htmlFor={`${ID}-start`}>First number</FieldLabel>
              <Input
                id={`${ID}-start`}
                value={start}
                disabled={locked}
                inputMode="numeric"
                className="w-36 tabular-nums"
                autoComplete="off"
                onChange={(event) => setStart(digitsOnly(event.target.value))}
              />
            </Field>
          </div>
          <Field data-invalid={check.error !== null}>
            <FieldDescription className="flex items-baseline justify-between gap-4">
              <span className="font-mono text-foreground">
                {check.example} … {check.last}
              </span>
              <span className="tabular-nums">
                {check.length}/{NUMBER_TEXT_MAX}
              </span>
            </FieldDescription>
            {check.error && <FieldError>{check.error}</FieldError>}
          </Field>
        </FieldGroup>
      </CardContent>
      {!locked && (
        <CardFooter>
          <Button
            disabled={!changed || check.error !== null || save.isPending}
            onClick={() =>
              save.mutate(
                { wristbandId: wristband.id, format },
                {
                  onSuccess: () => toast.success("Saved"),
                  onError: (error) => toast.error(commandErrorMessage(error)),
                }
              )
            }
          >
            {save.isPending && <Spinner data-icon="inline-start" />}
            Save
          </Button>
        </CardFooter>
      )}
    </Card>
  )
}
