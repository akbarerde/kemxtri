import { IconCopy } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"

/** A folder or file path in mono, with a copy button. */
export function PathValue({ label, path }: { label: string; path: string }) {
  return (
    <div className="flex min-w-0 items-center gap-1">
      <span className="truncate font-mono text-xs" title={path}>
        {path}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        className="shrink-0"
        aria-label={`Copy the ${label.toLowerCase()} path`}
        onClick={() => {
          navigator.clipboard
            .writeText(path)
            .then(() => toast.success("Path copied"))
            .catch(() => toast.error("Couldn't copy the path."))
        }}
      >
        <IconCopy />
      </Button>
    </div>
  )
}
