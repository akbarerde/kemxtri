import { useQuery } from "@tanstack/react-query"

import { studioProjectsQuery } from "./studio-queries"
import { useT } from "@/lib/i18n"
import type { ProjectSnapshot } from "@workspace/api-client"

import { snapshotLabel } from "./documents"
import { SalesSelect } from "./select-field"

export function ProjectPicker({
  value,
  existing,
  deleted,
  disabled,
  onChange,
}: {
  value: string
  existing: ProjectSnapshot | null
  deleted: boolean
  disabled: boolean
  onChange: (id: string) => void
}) {
  const t = useT()
  const { data: projects = [], isError } = useQuery({
    ...studioProjectsQuery,
    networkMode: "always",
  })
  const items = [
    { value: "", label: t("sales.noProject") },
    ...projects.map((project) => ({ value: project.id, label: project.name })),
  ]
  if (existing && !items.some((item) => item.value === existing.id)) {
    items.push({
      value: existing.id,
      label: snapshotLabel(t, existing.name, deleted),
    })
  }
  return (
    <>
      <SalesSelect
        id="sales-project"
        label={t("sales.project")}
        value={value}
        items={items}
        disabled={disabled}
        onChange={onChange}
        className="w-full"
      />
      {isError && (
        <p role="alert" className="text-sm text-destructive">
          {t("sales.projectsUnavailable")}
        </p>
      )}
    </>
  )
}
