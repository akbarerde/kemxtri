import { Skeleton } from "@kemxtri/ui/components/skeleton"

import { useT } from "@/lib/i18n"

export function TableSkeleton({
  columns = 4,
  rows = 5,
}: {
  columns?: number
  rows?: number
}) {
  const t = useT()
  const rowList = Array.from({ length: rows }, (_, i) => i)
  return (
    <div role="status" className="overflow-hidden rounded-lg border">
      <span className="sr-only">{t("app.loading")}</span>
      {rowList.map((row) => (
        <div
          key={row}
          className="flex h-10 items-center gap-3 border-b px-4 last:border-b-0 sm:gap-5"
        >
          {Array.from({ length: columns }, (_, column) => (
            <div key={column} className="min-w-0 flex-1">
              <Skeleton
                className={column % 2 === 0 ? "h-3 w-3/4" : "h-3 w-1/2"}
              />
            </div>
          ))}
        </div>
      ))}
    </div>
  )
}

export function PageSkeleton() {
  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex items-center justify-between gap-4">
        <Skeleton className="h-7 w-40 max-w-1/2" />
        <Skeleton className="h-8 w-24" />
      </div>
      <TableSkeleton />
    </div>
  )
}

export function ArtworkSkeleton() {
  const t = useT()
  return (
    <div role="status" className="flex flex-col gap-4">
      <span className="sr-only">{t("app.loading")}</span>
      <Skeleton className="aspect-225/20 w-full" />
      <div className="flex justify-between gap-4">
        <Skeleton className="h-8 w-42 max-w-1/2" />
        <Skeleton className="h-8 w-36 max-w-1/2" />
      </div>
    </div>
  )
}

export function CanvasSkeleton() {
  const t = useT()
  return (
    <div role="status" className="overflow-hidden rounded-xl border">
      <span className="sr-only">{t("app.loading")}</span>
      <div className="flex items-center justify-between gap-3 border-b p-2">
        <Skeleton className="h-7 w-40 max-w-1/2" />
        <Skeleton className="h-8 w-28" />
      </div>
      <div className="grid min-h-[min(48dvh,30rem)] grid-cols-[minmax(0,1fr)_28%]">
        <div className="grid place-items-center p-4">
          <Skeleton className="aspect-225/20 w-full" />
        </div>
        <div className="flex flex-col gap-3 border-l p-4">
          <Skeleton className="h-4 w-3/4" />
          <Skeleton className="h-4 w-1/2" />
          <Skeleton className="h-7 w-full" />
        </div>
      </div>
    </div>
  )
}
