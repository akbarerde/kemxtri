import { useRouter } from "@tanstack/react-router"
import type { ErrorComponentProps } from "@tanstack/react-router"
import { IconAlertTriangle, IconRefresh } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { commandErrorMessage } from "@/lib/ipc/errors"
import { useT } from "@/lib/i18n"

/**
 * What a page shows when its data couldn't load (its loader or a query
 * threw): the reason in the UI language and Try again, which reloads the
 * page's data.
 */
export function RouteError({ error, reset }: ErrorComponentProps) {
  const router = useRouter()
  const t = useT()

  return (
    <div className="flex flex-1 flex-col p-4 lg:p-6">
      <Empty className="flex-1 border border-dashed">
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <IconAlertTriangle />
          </EmptyMedia>
          <EmptyTitle>{t("page.error.title")}</EmptyTitle>
          <EmptyDescription>{commandErrorMessage(error)}</EmptyDescription>
        </EmptyHeader>
        <EmptyContent>
          <Button
            variant="outline"
            onClick={() => {
              reset()
              void router.invalidate()
            }}
          >
            <IconRefresh data-icon="inline-start" />
            {t("page.error.retry")}
          </Button>
        </EmptyContent>
      </Empty>
    </div>
  )
}
