import { Link } from "@tanstack/react-router"
import { Button } from "@workspace/ui/components/button"
import {
  Drawer,
  DrawerClose,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
  DrawerTrigger,
} from "@workspace/ui/components/drawer"
import { useIsMobile } from "@workspace/ui/hooks/use-mobile"

import { STATUS_LABEL_KEYS } from "./status"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { useT } from "@/lib/i18n"

/** A read-only summary of one wristband, opened from its table row. */
export function WristbandQuickView({ row }: { row: WristbandDto }) {
  const isMobile = useIsMobile()
  const t = useT()
  const details: Array<[string, string]> = [
    [t("wristband.project"), row.projectName],
    [t("wristband.category"), row.category],
    [t("wristband.material"), row.material || "—"],
    [t("wristband.quantity"), t.count(row.quantity)],
    [
      t("wristband.securityCut"),
      row.securityCut === "left" ? t("common.left") : t("common.right"),
    ],
    [t("common.status"), t(STATUS_LABEL_KEYS[row.status])],
    [t("common.description"), row.description || "—"],
    [t("common.created"), t.date(row.createdAtMs)],
    [t("common.updated"), t.date(row.updatedAtMs)],
  ]

  return (
    <Drawer swipeDirection={isMobile ? "down" : "right"}>
      <DrawerTrigger
        render={
          <Button
            variant="link"
            className="w-fit px-0 text-left font-medium text-foreground"
          />
        }
      >
        {row.name}
      </DrawerTrigger>
      <DrawerContent>
        <DrawerHeader className="gap-1">
          <DrawerTitle>{row.name}</DrawerTitle>
          <DrawerDescription>{row.projectName}</DrawerDescription>
        </DrawerHeader>
        <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-3 overflow-y-auto px-4 text-sm">
          {details.map(([label, value]) => (
            <div key={label} className="contents">
              <dt className="text-muted-foreground">{label}</dt>
              <dd className="tabular-nums">{value}</dd>
            </div>
          ))}
        </dl>
        <DrawerFooter>
          <Button
            render={
              <Link
                to="/projects/$projectId/wristbands/$wristbandId/artwork"
                params={{ projectId: row.projectId, wristbandId: row.id }}
              />
            }
          >
            {t("common.open")}
          </Button>
          <DrawerClose render={<Button variant="outline" />}>
            {t("common.close")}
          </DrawerClose>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  )
}
