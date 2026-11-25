import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import {
  AfterPrintingSection,
  CanvasKeysSection,
  DataHelpSection,
  FlowSection,
  PrintedSheetSection,
} from "@/features/help/help-sections"

export const Route = createFileRoute("/help")({
  component: HelpPage,
})

const SECTIONS = [
  { id: "flow", label: "From project to print" },
  { id: "after-printing", label: "After printing" },
  { id: "printed-sheet", label: "The printed sheet" },
  { id: "canvas-keys", label: "Canvas keys" },
  { id: "data", label: "Data & backups" },
]

function HelpPage() {
  return (
    <div className="flex flex-1 flex-col gap-8 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Help
        </h1>
        <p className="text-sm text-muted-foreground">
          How KEMXTRI Console turns artwork and data into print-ready wristband
          sheets.
        </p>
      </div>
      <div className="grid w-full max-w-5xl gap-8 lg:grid-cols-[12rem_minmax(0,1fr)]">
        <SectionNav
          title="Help"
          items={SECTIONS}
          className="flex-row flex-wrap items-center self-start lg:sticky lg:top-6 lg:flex-col lg:items-stretch"
        />
        <div className="flex min-w-0 flex-col gap-10">
          <FlowSection />
          <AfterPrintingSection />
          <PrintedSheetSection />
          <CanvasKeysSection />
          <DataHelpSection />
        </div>
      </div>
    </div>
  )
}
