import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import {
  AfterPrintingSection,
  CanvasKeysSection,
  DataHelpSection,
  FlowSection,
  PrintedSheetSection,
  SharingHelpSection,
} from "@/features/help/help-sections"
import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

export const Route = createFileRoute("/help")({
  component: HelpPage,
})

const SECTIONS: ReadonlyArray<{ id: string; labelKey: MessageKey }> = [
  { id: "flow", labelKey: "help.flow.title" },
  { id: "sharing", labelKey: "help.sharing.title" },
  { id: "after-printing", labelKey: "help.after.title" },
  { id: "printed-sheet", labelKey: "help.sheet.title" },
  { id: "canvas-keys", labelKey: "help.keys.title" },
  { id: "data", labelKey: "help.data.title" },
]

function HelpPage() {
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-8 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          {t("nav.help")}
        </h1>
        <p className="text-sm text-muted-foreground">{t("help.description")}</p>
      </div>
      <div className="grid w-full max-w-5xl gap-8 lg:grid-cols-[12rem_minmax(0,1fr)]">
        <SectionNav
          title={t("nav.help")}
          items={SECTIONS.map(({ id, labelKey }) => ({
            id,
            label: t(labelKey),
          }))}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <FlowSection />
          <SharingHelpSection />
          <AfterPrintingSection />
          <PrintedSheetSection />
          <CanvasKeysSection />
          <DataHelpSection />
        </div>
      </div>
    </div>
  )
}
