import { useQuery } from "@tanstack/react-query"
import { createFileRoute } from "@tanstack/react-router"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@workspace/ui/components/card"
import { Kbd } from "@workspace/ui/components/kbd"

import { backupInfoQuery } from "@/features/settings/queries"

export const Route = createFileRoute("/help")({
  component: HelpPage,
})

/** One numbered step of the flow. */
function Step({
  title,
  children,
}: {
  title: string
  children: React.ReactNode
}) {
  return (
    <li className="pl-1">
      <span className="block font-medium">{title}</span>
      <span className="mt-0.5 block text-muted-foreground">{children}</span>
    </li>
  )
}

function HelpPage() {
  const info = useQuery(backupInfoQuery)

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Help
        </h1>
        <p className="text-sm text-muted-foreground">
          How KEMXTRI Console turns artwork and data into print-ready wristband
          sheets.
        </p>
      </div>

      <div className="grid max-w-5xl gap-6 lg:grid-cols-2">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>From project to print</CardTitle>
            <CardDescription>
              Each wristband goes through these steps once; its status shows how
              far it is.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <ol className="flex list-decimal flex-col gap-3 pl-5 text-sm marker:text-muted-foreground">
              <Step title="Project">
                Projects → New Project. A project groups the wristbands of one
                event or client.
              </Step>
              <Step title="Wristband">
                Add Wristband: name, category, material and quantity (1 to
                100,000).
              </Step>
              <Step title="Artwork">
                A PDF, PNG or JPG of at most 5 MB. Artwork of exactly 225 × 20
                mm is placed as it is; other sizes are placed by Fill or Fit.
                Then choose the security cut side (the 25 mm closure end).
              </Step>
              <Step title="Data">
                Import an XLSX or CSV file, or Create Data with UID (random
                codes, never issued twice on this PC), Sequential Number and
                Static columns.
              </Step>
              <Step title="Canvas">
                Add text and QR code elements, each bound to a data column, and
                place them. The standard QR and number presets reproduce the
                reference positions. Save the canvas.
              </Step>
              <Step title="Preview">
                Check every sheet and row as it prints, and fix the problems the
                preview lists.
              </Step>
              <Step title="Generate">
                Choose a folder: KEMXTRI writes the print-ready PDF and the data
                file (XLSX or CSV), then locks the wristband so a reprint is
                identical.
              </Step>
            </ol>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>After printing</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-3 text-sm">
            <p>
              <span className="font-medium">New rows only.</span>{" "}
              <span className="text-muted-foreground">
                Rows added while the wristband is locked print on new sheets,
                continuing the PAGE numbers.
              </span>
            </p>
            <p>
              <span className="font-medium">Reprint sheets.</span>{" "}
              <span className="text-muted-foreground">
                Read the PAGE number on a damaged sheet and reprint it from the
                Generate dialog, exactly as printed (PDF only).
              </span>
            </p>
            <p>
              <span className="font-medium">Unlock.</span>{" "}
              <span className="text-muted-foreground">
                Needed to change the artwork, data or canvas of a printed
                wristband. After that, prints start again with All rows.
              </span>
            </p>
            <p>
              <span className="font-medium">Projects › History</span>{" "}
              <span className="text-muted-foreground">
                lists every run, and the{" "}
                <span className="font-medium text-foreground">
                  Code Registry
                </span>{" "}
                finds which wristband a UID belongs to.
              </span>
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>The printed sheet</CardTitle>
          </CardHeader>
          <CardContent>
            <ul className="flex list-disc flex-col gap-2 pl-5 text-sm text-muted-foreground">
              <li>Sheets are 455 × 315 mm, landscape.</li>
              <li>
                30 wristbands of 225 × 20 mm per sheet: two columns of 15, the
                left column filled first.
              </li>
              <li>
                The security cut of every wristband faces the sheet center.
              </li>
              <li>
                Each sheet is labeled “PAGE. n”; unused slots on the last sheet
                stay blank.
              </li>
              <li>
                Colors are CMYK (Japan Color 2001 Coated); text and QR codes
                print as vector outlines.
              </li>
            </ul>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Canvas keys</CardTitle>
          </CardHeader>
          <CardContent>
            <ul className="flex flex-col gap-2 text-sm text-muted-foreground">
              <li>
                Click an element to select it; drag it to move it (0.1 mm
                steps).
              </li>
              <li>
                <Kbd>←</Kbd> <Kbd>→</Kbd> <Kbd>↑</Kbd> <Kbd>↓</Kbd> move the
                selected element 0.1 mm; with <Kbd>Shift</Kbd>, 1 mm.
              </li>
              <li>
                <Kbd>Delete</Kbd> or <Kbd>Backspace</Kbd> removes the selected
                element.
              </li>
              <li>Leaving or closing with unsaved changes asks first.</li>
            </ul>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Data, backups and logs</CardTitle>
          </CardHeader>
          <CardContent className="flex flex-col gap-3 text-sm">
            <p className="text-muted-foreground">
              Everything is stored on this PC:
            </p>
            <p
              className="font-mono text-xs break-all"
              data-slot="help-data-dir"
            >
              {info.data?.dataDir ?? "…"}
            </p>
            <ul className="flex list-disc flex-col gap-2 pl-5 text-muted-foreground">
              <li>
                A backup is made once a day at startup (the newest 14 are kept)
                in{" "}
                <span className="font-mono text-xs break-all">
                  {info.data?.backupDir ?? "backups"}
                </span>
                . Back up and restore from Settings → Data.
              </li>
              <li>
                One project moves on its own as a .kemxtri file: Export… on the
                project page, Import… on the Projects page.
              </li>
              <li>
                Problems are written to logs\kemxtri.log in the data folder.
              </li>
            </ul>
          </CardContent>
        </Card>
      </div>
    </div>
  )
}
