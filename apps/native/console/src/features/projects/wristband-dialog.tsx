import { useQuery } from "@tanstack/react-query"
import { useNavigate } from "@tanstack/react-router"
import { toast } from "sonner"
import { Button } from "@workspace/ui/components/button"
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@workspace/ui/components/dialog"
import { Spinner } from "@workspace/ui/components/spinner"

import { useAddWristband, useUpdateWristband } from "./queries"
import { WRISTBAND_DEFAULTS } from "./schemas"
import { WristbandForm } from "./wristband-form"
import { useT } from "@/lib/i18n"
import { dataQuery } from "@/features/dataset/queries"
import type { WristbandDto } from "@/lib/ipc/bindings"

const FORM_ID = "wristband-dialog"

interface WristbandDialogProps {
  projectId: string
  /** The wristband to edit; without one, the dialog adds a new one. */
  wristband?: WristbandDto
  open: boolean
  onOpenChange: (open: boolean) => void
}

/**
 * Adds a wristband (then opens its Artwork tab) or edits one: name,
 * description, category, material and quantity.
 */
export function WristbandDialog({
  projectId,
  wristband,
  open,
  onOpenChange,
}: WristbandDialogProps) {
  const t = useT()
  const add = useAddWristband()
  const update = useUpdateWristband()
  const navigate = useNavigate()
  const { data } = useQuery({
    ...dataQuery(wristband?.id ?? ""),
    enabled: open && wristband !== undefined,
  })
  const editing = wristband !== undefined
  const mutation = editing ? update : add

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        onOpenChange(next)
        if (!next) {
          add.reset()
          update.reset()
        }
      }}
    >
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {editing ? t("wristband.editTitle") : t("wristband.addTitle")}
          </DialogTitle>
          <DialogDescription>
            {editing
              ? t("wristband.editDescription")
              : t("wristband.addDescription")}
          </DialogDescription>
        </DialogHeader>
        <WristbandForm
          id={FORM_ID}
          defaultValues={
            wristband
              ? {
                  name: wristband.name,
                  description: wristband.description,
                  category: wristband.category,
                  material: wristband.material,
                  quantity: t.count(wristband.quantity),
                }
              : WRISTBAND_DEFAULTS
          }
          securityCut={wristband?.securityCut ?? "left"}
          quantityFollowsData={data?.source === "imported"}
          wristbandId={wristband?.id}
          serverError={mutation.error}
          onSubmit={(input) => {
            if (wristband) {
              update.mutate(
                { id: wristband.id, input },
                {
                  onSuccess: () => {
                    onOpenChange(false)
                    update.reset()
                    toast.success(t("common.saved"))
                  },
                }
              )
            } else {
              add.mutate(
                { projectId, input },
                {
                  onSuccess: (created) => {
                    onOpenChange(false)
                    add.reset()
                    void navigate({
                      to: "/projects/$projectId/wristbands/$wristbandId/artwork",
                      params: { projectId, wristbandId: created.id },
                    })
                  },
                }
              )
            }
          }}
        />
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>
            {t("common.cancel")}
          </DialogClose>
          <Button type="submit" form={FORM_ID} disabled={mutation.isPending}>
            {mutation.isPending && <Spinner data-icon="inline-start" />}
            {editing ? t("common.save") : t("wristband.addAction")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
