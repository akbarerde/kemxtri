import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

/** A page that is planned but not built yet: its title and "Soon". */
export function SoonPage({
  title,
  icon,
}: {
  title: string
  icon: React.ReactNode
}) {
  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <h1 className="font-heading text-2xl font-semibold tracking-tight">
        {title}
      </h1>
      <Empty className="flex-1 border border-dashed">
        <EmptyHeader>
          <EmptyMedia variant="icon">{icon}</EmptyMedia>
          <EmptyTitle>Soon</EmptyTitle>
          <EmptyDescription>This page is on its way.</EmptyDescription>
        </EmptyHeader>
      </Empty>
    </div>
  )
}
