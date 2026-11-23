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

import { formatQuantity } from "./quantity"
import { STATUS_LABELS } from "./status"
import type { WristbandDto } from "@/lib/ipc/bindings"
import { formatDate } from "@/lib/format"

const onOff = (on: boolean) => (on ? "On" : "Off")

/** A read-only summary of one wristband, opened from its table row. */
export function WristbandQuickView({ row }: { row: WristbandDto }) {
  const isMobile = useIsMobile()
  const details: Array<[string, string]> = [
    ["Project", row.projectName],
    ["Category", row.category],
    ["Quantity", formatQuantity(row.quantity)],
    ["Security cut", row.securityCut === "left" ? "Left" : "Right"],
    ["QR code", onOff(row.qrCode)],
    ["Sequential number", onOff(row.sequentialNumber)],
    ["Status", STATUS_LABELS[row.status]],
    ["Created", formatDate(row.createdAtMs)],
    ["Updated", formatDate(row.updatedAtMs)],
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
                to="/projects/$projectId/wristbands/$wristbandId"
                params={{ projectId: row.projectId, wristbandId: row.id }}
              />
            }
          >
            Open
          </Button>
          <DrawerClose render={<Button variant="outline" />}>Close</DrawerClose>
        </DrawerFooter>
      </DrawerContent>
    </Drawer>
  )
}
