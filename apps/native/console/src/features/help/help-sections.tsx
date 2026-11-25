import { useQuery } from "@tanstack/react-query"
import { Link } from "@tanstack/react-router"
import { IconArrowRight } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import { Kbd, KbdGroup } from "@workspace/ui/components/kbd"

import { PathValue } from "@/components/path-value"
import { backupInfoQuery } from "@/features/settings/queries"
import {
  SettingRow,
  SettingsSection,
} from "@/features/settings/settings-section"

/** A plain value on the right of a row. */
function Value({ children }: { children: React.ReactNode }) {
  return <span className="text-sm sm:text-right">{children}</span>
}

/** A step's title with its number in a small circle. */
function StepLabel({ n, title }: { n: number; title: string }) {
  return (
    <span className="flex items-center gap-2">
      <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-medium tabular-nums">
        {n}
      </span>
      {title}
    </span>
  )
}

const STEPS: ReadonlyArray<{ title: string; text: string }> = [
  {
    title: "Project",
    text: "A project groups the wristbands of one event or client. Create one with New Project.",
  },
  {
    title: "Wristband",
    text: "Add Wristband: name, category, material and quantity (1 to 100,000).",
  },
  {
    title: "Artwork",
    text: "A PDF, PNG or JPG of at most 5 MB. Artwork of exactly 225 × 20 mm is placed as it is; other sizes are placed by Fill or Fit. Then choose the security cut side (the 25 mm closure end).",
  },
  {
    title: "Data",
    text: "Import an XLSX or CSV file, or Create Data with UID (random codes, never issued twice on this PC), Sequential Number and Static columns.",
  },
  {
    title: "Canvas",
    text: "Add text and QR code elements, each bound to a data column, and place them. The standard QR and number presets reproduce the reference positions. Save the canvas.",
  },
  {
    title: "Preview",
    text: "Check every sheet and row as it prints, and fix the problems the preview lists.",
  },
  {
    title: "Generate",
    text: "Choose a folder: KEMXTRI writes the print-ready PDF and the data file (XLSX or CSV), then locks the wristband so a reprint is identical.",
  },
]

/** The seven steps from a new project to print-ready sheets. */
export function FlowSection() {
  return (
    <SettingsSection
      id="flow"
      title="From project to print"
      description="Each wristband goes through these steps once; its status shows how far it is."
    >
      {STEPS.map((step, index) => (
        <SettingRow
          key={step.title}
          label={<StepLabel n={index + 1} title={step.title} />}
          description={step.text}
        >
          {index === 0 && (
            <Button
              variant="outline"
              size="sm"
              render={<Link to="/projects" />}
            >
              Open Projects
              <IconArrowRight data-icon="inline-end" />
            </Button>
          )}
        </SettingRow>
      ))}
    </SettingsSection>
  )
}

/** What can happen to a wristband once it has printed. */
export function AfterPrintingSection() {
  return (
    <SettingsSection
      id="after-printing"
      title="After printing"
      description="A printed wristband is locked, so every reprint matches the first."
    >
      <SettingRow
        label="New rows only"
        description="Rows added while the wristband is locked print on new sheets, continuing the PAGE numbers."
      />
      <SettingRow
        label="Reprint sheets"
        description="Read the PAGE number on a damaged sheet and reprint it from the Generate dialog, exactly as printed (PDF only)."
      />
      <SettingRow
        label="Unlock"
        description="Needed to change the artwork, data or canvas of a printed wristband. After that, prints start again with All rows."
      />
      <SettingRow
        label="History & Registry"
        description="History lists every run; the Registry finds which wristband a UID belongs to."
      >
        <Button variant="outline" size="sm" render={<Link to="/exports" />}>
          History
        </Button>
        <Button variant="outline" size="sm" render={<Link to="/codes" />}>
          Registry
        </Button>
      </SettingRow>
    </SettingsSection>
  )
}

/** The fixed geometry and color of every printed sheet. */
export function PrintedSheetSection() {
  const rows: ReadonlyArray<[string, string]> = [
    ["Sheet size", "455 × 315 mm, landscape"],
    ["Wristbands per sheet", "30 of 225 × 20 mm"],
    ["Layout", "Two columns of 15, left column first"],
    ["Security cut", "Faces the sheet center"],
    ["Page label", "“PAGE. n”; unused slots on the last sheet stay blank"],
    ["Colors", "CMYK (Japan Color 2001 Coated), vector text and QR codes"],
  ]

  return (
    <SettingsSection id="printed-sheet" title="The printed sheet">
      {rows.map(([label, value]) => (
        <SettingRow key={label} label={label}>
          <Value>{value}</Value>
        </SettingRow>
      ))}
    </SettingsSection>
  )
}

/** The canvas's mouse and keyboard controls. */
export function CanvasKeysSection() {
  return (
    <SettingsSection id="canvas-keys" title="Canvas keys">
      <SettingRow label="Select an element">
        <Value>Click</Value>
      </SettingRow>
      <SettingRow label="Move it" description="In 0.1 mm steps.">
        <Value>Drag</Value>
      </SettingRow>
      <SettingRow label="Nudge 0.1 mm">
        <KbdGroup>
          <Kbd>←</Kbd>
          <Kbd>→</Kbd>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label="Nudge 1 mm">
        <KbdGroup>
          <Kbd>Shift</Kbd>
          <span className="text-sm text-muted-foreground">+</span>
          <Kbd>Arrow</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label="Remove it">
        <KbdGroup>
          <Kbd>Delete</Kbd>
          <span className="text-sm text-muted-foreground">or</span>
          <Kbd>Backspace</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow
        label="Unsaved changes"
        description="Leaving the canvas or closing the app asks first."
      />
    </SettingsSection>
  )
}

/** Where the data, backups and log are, with a way to Settings. */
export function DataHelpSection() {
  const info = useQuery(backupInfoQuery)
  const path = (value: string | undefined, label: string) =>
    value ? (
      <PathValue label={label} path={value} />
    ) : (
      <span className="text-sm text-muted-foreground">…</span>
    )
  const dataDir = info.data?.dataDir

  return (
    <SettingsSection
      id="data"
      title="Data & backups"
      description="Everything is stored on this PC."
    >
      <SettingRow
        label="Data folder"
        description="The database and the artwork files."
      >
        {path(dataDir, "Data folder")}
      </SettingRow>
      <SettingRow
        label="Backup folder"
        description="A backup is made once a day at start-up; the newest 14 are kept."
      >
        {path(info.data?.backupDir, "Backup folder")}
      </SettingRow>
      <SettingRow
        label="One project"
        description="Moves on its own as a .kemxtri file: Export… on the project page, Import… on the Projects page."
      />
      <SettingRow label="Log file" description="Problems are written here.">
        {path(dataDir && `${dataDir}\\logs\\kemxtri.log`, "Log file")}
      </SettingRow>
      <SettingRow
        label="Back up or restore"
        description="Make a backup now, or replace all data with one."
      >
        <Button
          variant="outline"
          size="sm"
          render={<Link to="/settings" hash="data" />}
        >
          Open Settings
          <IconArrowRight data-icon="inline-end" />
        </Button>
      </SettingRow>
    </SettingsSection>
  )
}
