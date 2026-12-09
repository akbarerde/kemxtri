import { useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { IconDownload } from "@tabler/icons-react"
import { openUrl } from "@tauri-apps/plugin-opener"
import { toast } from "sonner"
import { Button } from "@kemxtri/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@kemxtri/ui/components/dialog"
import { SidebarMenuButton } from "@kemxtri/ui/components/sidebar"
import { Spinner } from "@kemxtri/ui/components/spinner"

import { appInfoQuery } from "@/lib/ipc/queries"
import { useT } from "@/lib/i18n"

/** GitHub's latest-release endpoint for this repository. */
const LATEST_RELEASE_URL =
  "https://api.github.com/repos/akbarerde/kemxtri/releases/latest"

interface LatestRelease {
  version: string
  url: string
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
 * Checks GitHub's latest release against this app's version and, when a
 * newer release exists, offers to open its download page. The check runs
 * only on click; the app itself stays fully offline.
 */
export function UpdateAppButton() {
  const t = useT()
  const { data: info } = useQuery(appInfoQuery)
  const [checking, setChecking] = useState(false)
  const [release, setRelease] = useState<LatestRelease | null>(null)

  const check = async () => {
    setChecking(true)
    try {
      const response = await fetch(LATEST_RELEASE_URL, {
        headers: { Accept: "application/vnd.github+json" },
      })
      if (!response.ok) throw new Error(String(response.status))
      const body = (await response.json()) as {
        tag_name?: string
        html_url?: string
      }
      const version = body.tag_name?.replace(/^v/, "") ?? ""
      const url = body.html_url ?? ""
      if (!version || !url) throw new Error("unexpected response")
      if (isNewer(version, info?.version ?? "")) {
        setRelease({ version, url })
      } else {
        toast.success(t("update.upToDate", { version: info?.version ?? "" }))
      }
    } catch {
      toast.error(t("update.failed"))
    } finally {
      setChecking(false)
    }
  }

  return (
    <>
      <SidebarMenuButton
        tooltip={t("update.check")}
        aria-label={t("update.check")}
        disabled={checking}
        onClick={() => void check()}
      >
        {checking ? <Spinner /> : <IconDownload />}
        <span>{t("update.check")}</span>
      </SidebarMenuButton>
      <Dialog
        open={release !== null}
        onOpenChange={(open) => {
          if (!open) setRelease(null)
        }}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("update.availableTitle")}</DialogTitle>
            <DialogDescription>
              {t("update.available", {
                version: release?.version ?? "",
                current: info?.version ?? "",
              })}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <DialogClose render={<Button variant="outline" />}>
              {t("common.cancel")}
            </DialogClose>
            <Button
              onClick={() => {
                if (!release) return
                void openUrl(release.url).catch(() =>
                  toast.error(t("update.failed"))
                )
              }}
            >
              {t("update.download")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
