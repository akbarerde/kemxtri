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
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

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

const STEPS: ReadonlyArray<{ title: MessageKey; text: MessageKey }> = [
  { title: "help.flow.project", text: "help.flow.projectText" },
  { title: "help.flow.wristband", text: "help.flow.wristbandText" },
  { title: "help.flow.artwork", text: "help.flow.artworkText" },
  { title: "help.flow.data", text: "help.flow.dataText" },
  { title: "help.flow.canvas", text: "help.flow.canvasText" },
  { title: "help.flow.preview", text: "help.flow.previewText" },
  { title: "help.flow.generate", text: "help.flow.generateText" },
]

/** The seven steps from a new project to print-ready sheets. */
export function FlowSection() {
  const t = useT()

  return (
    <SettingsSection
      id="flow"
      title={t("help.flow.title")}
      description={t("help.flow.description")}
    >
      {STEPS.map((step, index) => (
        <SettingRow
          key={step.title}
          label={<StepLabel n={index + 1} title={t(step.title)} />}
          description={t(step.text)}
        >
          {index === 0 && (
            <Button
              variant="outline"
              size="sm"
              render={<Link to="/projects" />}
            >
              {t("help.flow.openProjects")}
              <IconArrowRight data-icon="inline-end" />
            </Button>
          )}
        </SettingRow>
      ))}
    </SettingsSection>
  )
}

/** Shared projects, offline printing, and the central code registry. */
export function SharingHelpSection() {
  const t = useT()

  return (
    <SettingsSection id="sharing" title={t("help.sharing.title")}>
      <SettingRow
        label={t("help.sharing.signIn")}
        description={t("help.sharing.signInText")}
      />
      <SettingRow
        label={t("help.sharing.projects")}
        description={t("help.sharing.projectsText")}
      />
      <SettingRow
        label={t("help.sharing.offline")}
        description={t("help.sharing.offlineText")}
      />
      <SettingRow
        label={t("help.sharing.locks")}
        description={t("help.sharing.locksText")}
      />
      <SettingRow
        label={t("help.sharing.update")}
        description={t("help.sharing.updateText")}
      />
      <SettingRow
        label={t("help.sharing.codes")}
        description={t("help.sharing.codesText")}
      />
    </SettingsSection>
  )
}

/** What can happen to a wristband once it has printed. */
export function AfterPrintingSection() {
  const t = useT()

  return (
    <SettingsSection
      id="after-printing"
      title={t("help.after.title")}
      description={t("help.after.description")}
    >
      <SettingRow
        label={t("help.after.newRows")}
        description={t("help.after.newRowsText")}
      />
      <SettingRow
        label={t("help.after.reprint")}
        description={t("help.after.reprintText")}
      />
      <SettingRow
        label={t("help.after.unlock")}
        description={t("help.after.unlockText")}
      />
      <SettingRow
        label={t("help.after.historyRegistry")}
        description={t("help.after.historyRegistryText")}
      >
        <Button variant="outline" size="sm" render={<Link to="/exports" />}>
          {t("nav.history")}
        </Button>
        <Button variant="outline" size="sm" render={<Link to="/codes" />}>
          {t("nav.codes")}
        </Button>
      </SettingRow>
    </SettingsSection>
  )
}

/** The fixed geometry and color of every printed sheet. */
export function PrintedSheetSection() {
  const t = useT()
  const rows: ReadonlyArray<[MessageKey, MessageKey]> = [
    ["help.sheet.size", "help.sheet.sizeValue"],
    ["help.sheet.perSheet", "help.sheet.perSheetValue"],
    ["help.sheet.layout", "help.sheet.layoutValue"],
    ["help.sheet.securityCut", "help.sheet.securityCutValue"],
    ["help.sheet.pageLabel", "help.sheet.pageLabelValue"],
    ["help.sheet.colors", "help.sheet.colorsValue"],
  ]

  return (
    <SettingsSection id="printed-sheet" title={t("help.sheet.title")}>
      {rows.map(([label, value]) => (
        <SettingRow key={label} label={t(label)}>
          <Value>{t(value)}</Value>
        </SettingRow>
      ))}
    </SettingsSection>
  )
}

/** The canvas's mouse and keyboard controls. */
export function CanvasKeysSection() {
  const t = useT()

  return (
    <SettingsSection id="canvas-keys" title={t("help.keys.title")}>
      <SettingRow label={t("help.keys.select")}>
        <Value>{t("help.keys.click")}</Value>
      </SettingRow>
      <SettingRow
        label={t("help.keys.rotate")}
        description={t("help.keys.rotateText")}
      >
        <Value>{t("help.keys.clickAgain")}</Value>
      </SettingRow>
      <SettingRow
        label={t("help.keys.move")}
        description={t("help.keys.moveText")}
      >
        <Value>{t("help.keys.drag")}</Value>
      </SettingRow>
      <SettingRow label={t("help.keys.nudgeSmall")}>
        <KbdGroup>
          <Kbd>←</Kbd>
          <Kbd>→</Kbd>
          <Kbd>↑</Kbd>
          <Kbd>↓</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label={t("help.keys.nudgeLarge")}>
        <KbdGroup>
          <Kbd>Shift</Kbd>
          <span className="text-sm text-muted-foreground">+</span>
          <Kbd>{t("help.keys.arrow")}</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label={t("help.keys.remove")}>
        <KbdGroup>
          <Kbd>Delete</Kbd>
          <span className="text-sm text-muted-foreground">
            {t("help.keys.or")}
          </span>
          <Kbd>Backspace</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label={t("help.keys.undo")}>
        <KbdGroup>
          <Kbd>Ctrl+Z</Kbd>
          <Kbd>Ctrl+Y</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow label={t("help.keys.group")}>
        <KbdGroup>
          <Kbd>Ctrl+G</Kbd>
          <Kbd>Ctrl+U</Kbd>
        </KbdGroup>
      </SettingRow>
      <SettingRow
        label={t("help.keys.zoom")}
        description={t("help.keys.zoomText")}
      >
        <Value>{t("help.keys.wheel")}</Value>
      </SettingRow>
      <SettingRow
        label={t("help.keys.all")}
        description={t("help.keys.allText")}
      />
      <SettingRow
        label={t("help.keys.unsaved")}
        description={t("help.keys.unsavedText")}
      />
    </SettingsSection>
  )
}

/** Where the data, backups and log are, with a way to Settings. */
export function DataHelpSection() {
  const t = useT()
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
      title={t("help.data.title")}
      description={t("help.data.description")}
    >
      <SettingRow
        label={t("help.data.dataFolder")}
        description={t("help.data.dataFolderText")}
      >
        {path(dataDir, t("help.data.dataFolder"))}
      </SettingRow>
      <SettingRow
        label={t("help.data.backupFolder")}
        description={t("help.data.backupFolderText")}
      >
        {path(info.data?.backupDir, t("help.data.backupFolder"))}
      </SettingRow>
      <SettingRow
        label={t("help.data.oneProject")}
        description={t("help.data.oneProjectText")}
      />
      <SettingRow
        label={t("help.data.logFile")}
        description={t("help.data.logFileText")}
      >
        {path(
          dataDir && `${dataDir}\\logs\\kemxtri.log`,
          t("help.data.logFile")
        )}
      </SettingRow>
      <SettingRow
        label={t("help.data.backupRestore")}
        description={t("help.data.backupRestoreText")}
      >
        <Button
          variant="outline"
          size="sm"
          render={<Link to="/settings" hash="data" />}
        >
          {t("help.data.openSettings")}
          <IconArrowRight data-icon="inline-end" />
        </Button>
      </SettingRow>
    </SettingsSection>
  )
}
