import { useEffect, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconDownload } from "@tabler/icons-react"
import { openUrl } from "@tauri-apps/plugin-opener"
import { toast } from "sonner"

import { Button } from "@kemxtri/ui/components/button"
import { appInfoQuery } from "@/lib/ipc/queries"
import { useT } from "@/lib/i18n"

/** GitHub's latest-release endpoint for this repository. */
const LATEST_RELEASE_URL =
  "https://api.github.com/repos/akbarerde/kemxtri/releases/latest"

interface LatestRelease {
  version: string
  url: string
}

/** Only ever open release pages on github.com over HTTPS. */
function isGithubUrl(value: string): boolean {
  try {
    const url = new URL(value)
    return url.protocol === "https:" && url.hostname === "github.com"
  } catch {
    return false
  }
}

/** Whether `latest` (a tag like `v0.2.0`) is newer than `current` (`0.1.0`). */
function isNewer(latest: string, current: string): boolean {
  const parse = (value: string) =>
    value
      .replace(/^v/, "")
      .split(".")
      .map((part) => Number.parseInt(part, 10) || 0)
  const a = parse(latest)
  const b = parse(current)
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] ?? 0) !== (b[i] ?? 0)) return (a[i] ?? 0) > (b[i] ?? 0)
  }
  return false
}

/**
 * Header update button, just left of the window controls. It checks
 * GitHub's latest release once on mount and renders nothing until a newer
 * release exists; clicking opens that release's download page. A failed
 * check (offline, private repo) simply stays hidden.
 */
export function UpdateAppButton() {
  const t = useT()
  const { data: info } = useQuery(appInfoQuery)
  const [release, setRelease] = useState<LatestRelease | null>(null)

  useEffect(() => {
    if (!info) return
    let cancelled = false
    fetch(LATEST_RELEASE_URL, {
      headers: { Accept: "application/vnd.github+json" },
    })
      .then((response) => {
        if (!response.ok) throw new Error(String(response.status))
        return response.json() as Promise<{
          tag_name?: string
          html_url?: string
        }>
      })
      .then((body) => {
        const version = body.tag_name?.replace(/^v/, "") ?? ""
        const url = body.html_url ?? ""
        if (
          !cancelled &&
          version &&
          isGithubUrl(url) &&
          isNewer(version, info.version)
        ) {
          setRelease({ version, url })
        }
      })
      .catch(() => {})
    return () => {
      cancelled = true
    }
  }, [info])

  if (!release) return null

  return (
    <Button
      size="sm"
      className="mr-1"
      aria-label={t("update.available", {
        version: release.version,
        current: info?.version ?? "",
      })}
      onClick={() =>
        void openUrl(release.url).catch(() =>
          toast.error(t("update.failed"))
        )
      }
    >
      <IconDownload data-icon="inline-start" />
      {t("update.pill", { version: release.version })}
    </Button>
  )
}
