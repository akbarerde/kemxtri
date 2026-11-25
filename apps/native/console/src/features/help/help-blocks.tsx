import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import {
  IconArrowRight,
  IconHistory,
  IconLockOpen,
  IconRefresh,
  IconRowInsertBottom,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Kbd, KbdGroup } from "@workspace/ui/components/kbd"

import { PathValue } from "@/components/path-value"
import { backupInfoQuery } from "@/features/settings/queries"

/** A titled part of the Help page, reachable from "On this page". */
export function HelpSection({
  id,
  title,
  description,
  children,
}: {
  id: string
  title: string
  description?: React.ReactNode
  children: React.ReactNode
}) {
  return (
    <section
      id={id}
      aria-labelledby={`${id}-title`}
      className="flex scroll-mt-6 flex-col gap-4"
    >
      <div className="flex flex-col gap-1">
        <h2 id={`${id}-title`} className="font-heading text-lg font-medium">
          {title}
        </h2>
        {description && (
          <p className="text-sm text-muted-foreground">{description}</p>
        )}
      </div>
      {children}
    </section>
  )
}

function Tile({
  icon,
  title,
  children,
}: {
  icon: React.ReactNode
  title: string
  children: React.ReactNode
}) {
  return (
    <div className="flex gap-4 rounded-xl border bg-card p-5 text-card-foreground shadow-xs">
      <span
        aria-hidden
        className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-muted [&>svg]:size-5"
      >
        {icon}
      </span>
      <div className="flex min-w-0 flex-col gap-1">
        <h3 className="text-sm font-medium">{title}</h3>
        <div className="text-sm text-muted-foreground">{children}</div>
      </div>
    </div>
  )
}

/** What can happen to a wristband once it has printed. */
export function AfterPrintingTiles() {
  return (
    <div className="grid gap-4 md:grid-cols-2">
      <Tile icon={<IconRowInsertBottom />} title="New rows only">
        Rows added while the wristband is locked print on new sheets, continuing
        the PAGE numbers.
      </Tile>
      <Tile icon={<IconRefresh />} title="Reprint sheets">
        Read the PAGE number on a damaged sheet and reprint it from the Generate
        dialog, exactly as printed (PDF only).
      </Tile>
      <Tile icon={<IconLockOpen />} title="Unlock">
        Needed to change the artwork, data or canvas of a printed wristband.
        After that, prints start again with All rows.
      </Tile>
      <Tile icon={<IconHistory />} title="History & Registry">
        <Link
          to="/exports"
          className="text-foreground underline-offset-4 hover:underline"
        >
          History
        </Link>{" "}
        lists every run; the{" "}
        <Link
          to="/codes"
          className="text-foreground underline-offset-4 hover:underline"
        >
          Registry
        </Link>{" "}
        finds which wristband a UID belongs to.
      </Tile>
    </div>
  )
}

/** Label and value rows in a bordered card. */
function DefinitionList({
  rows,
}: {
  rows: ReadonlyArray<{ label: string; value: React.ReactNode }>
}) {
  return (
    <dl className="divide-y rounded-xl border bg-card text-sm text-card-foreground shadow-xs">
      {rows.map((row) => (
        <div
          key={row.label}
          className="flex flex-col gap-1 px-5 py-3.5 sm:flex-row sm:items-center sm:justify-between sm:gap-8"
        >
          <dt className="text-muted-foreground">{row.label}</dt>
          <dd className="min-w-0 sm:flex sm:justify-end sm:text-right">
            {row.value}
          </dd>
        </div>
      ))}
    </dl>
  )
}

/** The fixed geometry and color of every printed sheet. */
export function SheetSpecs() {
  return (
    <DefinitionList
      rows={[
        { label: "Sheet size", value: "455 × 315 mm, landscape" },
        { label: "Wristbands per sheet", value: "30 of 225 × 20 mm" },
        { label: "Layout", value: "Two columns of 15, left column first" },
        { label: "Security cut", value: "Faces the sheet center" },
        {
          label: "Page label",
          value: "“PAGE. n”; unused slots on the last sheet stay blank",
        },
        {
          label: "Colors",
          value: "CMYK (Japan Color 2001 Coated), vector text and QR codes",
        },
      ]}
    />
  )
}

/** The canvas's mouse and keyboard controls. */
export function CanvasKeys() {
  return (
    <div className="flex flex-col gap-3">
      <DefinitionList
        rows={[
          { label: "Select an element", value: "Click" },
          { label: "Move it in 0.1 mm steps", value: "Drag" },
          {
            label: "Nudge 0.1 mm",
            value: (
              <KbdGroup>
                <Kbd>←</Kbd>
                <Kbd>→</Kbd>
                <Kbd>↑</Kbd>
                <Kbd>↓</Kbd>
              </KbdGroup>
            ),
          },
          {
            label: "Nudge 1 mm",
            value: (
              <KbdGroup>
                <Kbd>Shift</Kbd>
                <span className="text-muted-foreground">+</span>
                <Kbd>Arrow</Kbd>
              </KbdGroup>
            ),
          },
          {
            label: "Remove it",
            value: (
              <KbdGroup>
                <Kbd>Delete</Kbd>
                <span className="text-muted-foreground">or</span>
                <Kbd>Backspace</Kbd>
              </KbdGroup>
            ),
          },
        ]}
      />
      <p className="text-sm text-muted-foreground">
        Leaving the canvas or closing the app with unsaved changes asks first.
      </p>
    </div>
  )
}

/** Where the data, backups and log are, with a way to Settings. */
export function DataAndBackups() {
  const info = useQuery(backupInfoQuery)
  const path = (value: string | undefined, label: string) =>
    value ? (
      <PathValue label={label} path={value} />
    ) : (
      <span className="text-muted-foreground">…</span>
    )

  return (
    <div className="flex flex-col gap-4">
      <DefinitionList
        rows={[
          {
            label: "Data folder",
            value: path(info.data?.dataDir, "Data folder"),
          },
          {
            label: "Backup folder",
            value: path(info.data?.backupDir, "Backup folder"),
          },
          { label: "Automatic backups", value: "Daily at start-up, newest 14" },
          { label: "One project", value: ".kemxtri file: Export… / Import…" },
          { label: "Log file", value: "logs\\kemxtri.log in the data folder" },
        ]}
      />
      <Button
        variant="outline"
        size="sm"
        className="w-fit"
        render={<Link to="/settings" hash="data" />}
      >
        Back up or restore in Settings
        <IconArrowRight data-icon="inline-end" />
      </Button>
    </div>
  )
}
