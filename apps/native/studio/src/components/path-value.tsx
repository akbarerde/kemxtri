import { IconCopy } from "@tabler/icons-react"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"

import { useT } from "@/lib/i18n"

/** A folder or file path in mono, with a copy button. */
export function PathValue({ label, path }: { label: string; path: string }) {
  const t = useT()

  return (
    <div className="flex min-w-0 items-center gap-1">
      <span className="truncate font-mono text-xs" title={path}>
        {path}
      </span>
      <Button
        variant="ghost"
        size="icon-xs"
        className="shrink-0"
        aria-label={t("common.copyPath", { label: label.toLowerCase() })}
        onClick={() => {
          navigator.clipboard
            .writeText(path)
            .then(() => toast.success(t("common.pathCopied")))
            .catch(() => toast.error(t("common.pathNotCopied")))
        }}
      >
        <IconCopy />
      </Button>
    </div>
  )
}
