import { useState } from "react"
import { useSuspenseQuery } from "@tanstack/react-query"
import { IconBuildingStore, IconPlus, IconUsers } from "@tabler/icons-react"
import { Button } from "@workspace/ui/components/button"
import {
  Empty,
  EmptyContent,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "@workspace/ui/components/empty"

import { PartnerDialog } from "./partner-dialog"
import { PartnersTable } from "./partners-table"
import { partnersQuery } from "./queries"
import { useT } from "@/lib/i18n"
import type { PartnerDto, PartnerKind } from "@workspace/api-client"

export function PartnersPage({ kind }: { kind: PartnerKind }) {
  const { data: rows } = useSuspenseQuery(partnersQuery(kind))
  const [editing, setEditing] = useState<PartnerDto | "new" | null>(null)
  const t = useT()
  const isCustomer = kind === "customer"
  const addLabel = t(
    isCustomer ? "partners.addCustomer" : "partners.addSupplier"
  )
  const addButton = (
    <Button onClick={() => setEditing("new")}>
      <IconPlus data-icon="inline-start" />
      {addLabel}
    </Button>
  )

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-6 p-4 lg:p-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="font-heading text-2xl font-semibold tracking-tight">
            {t(isCustomer ? "nav.customer" : "nav.supplier")}
          </h1>
          <p className="text-sm text-muted-foreground">
            {t(
              isCustomer
                ? "partners.customersDescription"
                : "partners.suppliersDescription"
            )}
          </p>
        </div>
        {rows.length > 0 && addButton}
      </div>
      {rows.length > 0 ? (
        <PartnersTable rows={rows} onEdit={setEditing} />
      ) : (
        <Empty className="border">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              {isCustomer ? <IconUsers /> : <IconBuildingStore />}
            </EmptyMedia>
            <EmptyTitle>
              {t(isCustomer ? "partners.noCustomers" : "partners.noSuppliers")}
            </EmptyTitle>
          </EmptyHeader>
          <EmptyContent>{addButton}</EmptyContent>
        </Empty>
      )}
      {editing !== null && (
        <PartnerDialog
          kind={kind}
          partner={editing === "new" ? null : editing}
          onClose={() => setEditing(null)}
        />
      )}
    </div>
  )
}
