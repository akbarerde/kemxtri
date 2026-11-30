import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { useT } from "@/lib/i18n"
import type { MessageKey } from "@/lib/i18n"

/**
 * A page that is planned but not built yet: its title (the same as in the
 * sidebar) and "Soon", in the UI language.
 */
export function SoonPage({
  titleKey,
  icon,
}: {
  titleKey: MessageKey
  icon: React.ReactNode
}) {
  const t = useT()

  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <h1 className="font-heading text-2xl font-semibold tracking-tight">
        {t(titleKey)}
      </h1>
      <Empty className="flex-1 border border-dashed">
        <EmptyHeader>
          <EmptyMedia variant="icon">{icon}</EmptyMedia>
          <EmptyTitle>{t("page.soon.title")}</EmptyTitle>
          <EmptyDescription>{t("page.soon.description")}</EmptyDescription>
        </EmptyHeader>
      </Empty>
    </div>
  )
}
