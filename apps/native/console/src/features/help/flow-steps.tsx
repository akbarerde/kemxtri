import { Link } from "@tanstack/react-router"
import {
  IconArrowRight,
  IconEye,
  IconFolder,
  IconLayoutBoard,
  IconPhoto,
  IconPrinter,
  IconTable,
  IconTag,
} from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"

interface Step {
  title: string
  icon: React.ReactNode
  text: React.ReactNode
  /** A page of its own to open, when the step has one. */
  link?: { to: "/projects"; label: string }
}

const STEPS: ReadonlyArray<Step> = [
  {
    title: "Project",
    icon: <IconFolder />,
    text: "A project groups the wristbands of one event or client. Create one with New Project.",
    link: { to: "/projects", label: "Open Projects" },
  },
  {
    title: "Wristband",
    icon: <IconTag />,
    text: "Add Wristband: name, category, material and quantity (1 to 100,000).",
  },
  {
    title: "Artwork",
    icon: <IconPhoto />,
    text: "A PDF, PNG or JPG of at most 5 MB. Artwork of exactly 225 × 20 mm is placed as it is; other sizes are placed by Fill or Fit. Then choose the security cut side (the 25 mm closure end).",
  },
  {
    title: "Data",
    icon: <IconTable />,
    text: "Import an XLSX or CSV file, or Create Data with UID (random codes, never issued twice on this PC), Sequential Number and Static columns.",
  },
  {
    title: "Canvas",
    icon: <IconLayoutBoard />,
    text: "Add text and QR code elements, each bound to a data column, and place them. The standard QR and number presets reproduce the reference positions. Save the canvas.",
  },
  {
    title: "Preview",
    icon: <IconEye />,
    text: "Check every sheet and row as it prints, and fix the problems the preview lists.",
  },
  {
    title: "Generate",
    icon: <IconPrinter />,
    text: "Choose a folder: KEMXTRI writes the print-ready PDF and the data file (XLSX or CSV), then locks the wristband so a reprint is identical.",
  },
]

/** The seven steps from a new project to print-ready sheets. */
export function FlowSteps() {
  return (
    <ol className="flex flex-col rounded-xl border bg-card p-5 text-card-foreground shadow-xs sm:p-6">
      {STEPS.map((step, index) => (
        <li key={step.title} className="relative flex gap-4 pb-7 last:pb-0">
          {index < STEPS.length - 1 && (
            <span
              aria-hidden
              className="absolute top-11 bottom-1 left-5 w-px -translate-x-1/2 bg-border"
            />
          )}
          <span
            aria-hidden
            className="flex size-10 shrink-0 items-center justify-center rounded-full border bg-muted text-foreground [&>svg]:size-5"
          >
            {step.icon}
          </span>
          <div className="flex min-w-0 flex-1 flex-col gap-1 pt-0.5">
            <span className="text-xs font-medium text-muted-foreground tabular-nums">
              Step {index + 1}
            </span>
            <h3 className="font-medium">{step.title}</h3>
            <p className="max-w-prose text-sm text-muted-foreground">
              {step.text}
            </p>
            {step.link && (
              <Button
                variant="outline"
                size="sm"
                className="mt-2 w-fit"
                render={<Link to={step.link.to} />}
              >
                {step.link.label}
                <IconArrowRight data-icon="inline-end" />
              </Button>
            )}
          </div>
        </li>
      ))}
    </ol>
  )
}
