import { createFileRoute } from "@tanstack/react-router"

import { DataCard } from "@/features/settings/data-card"
import { backupInfoQuery } from "@/features/settings/queries"

export const Route = createFileRoute("/settings")({
  loader: ({ context }) => context.queryClient.ensureQueryData(backupInfoQuery),
  component: SettingsPage,
})

function SettingsPage() {
  return (
    <div className="flex flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-col gap-1">
        <h1 className="font-heading text-2xl font-semibold tracking-tight">
          Settings
        </h1>
        <p className="text-sm text-muted-foreground">
          Where KEMXTRI Console keeps its data, and its backups.
        </p>
      </div>
      <div className="max-w-3xl">
        <DataCard />
      </div>
    </div>
  )
}
