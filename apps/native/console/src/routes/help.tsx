import { createFileRoute } from "@tanstack/react-router"

import { SectionNav } from "@/components/section-nav"
import { FlowSteps } from "@/features/help/flow-steps"
import {
  AfterPrintingTiles,
  CanvasKeys,
  DataAndBackups,
  HelpSection,
  SheetSpecs,
} from "@/features/help/help-blocks"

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

      <div className="grid w-full max-w-6xl gap-10 lg:grid-cols-[minmax(0,1fr)_13rem]">
        <div className="flex min-w-0 flex-col gap-12">
          <HelpSection
            id="flow"
            title="From project to print"
            description="Each wristband goes through these steps once; its status shows how far it is."
          >
            <FlowSteps />
          </HelpSection>
          <HelpSection
            id="after-printing"
            title="After printing"
            description="A printed wristband is locked, so every reprint matches the first."
          >
            <AfterPrintingTiles />
          </HelpSection>
          <HelpSection id="printed-sheet" title="The printed sheet">
            <SheetSpecs />
          </HelpSection>
          <HelpSection id="canvas-keys" title="Canvas keys">
            <CanvasKeys />
          </HelpSection>
          <HelpSection
            id="data"
            title="Data & backups"
            description="Everything is stored on this PC."
          >
            <DataAndBackups />
          </HelpSection>
        </div>
        <SectionNav
          title="On this page"
          items={SECTIONS}
          className="hidden self-start lg:sticky lg:top-6 lg:flex"
        />
      </div>
    </div>
  )
}
