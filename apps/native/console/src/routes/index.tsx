import { createFileRoute, redirect } from "@tanstack/react-router"

// Console's home is the ERP dashboard.
export const Route = createFileRoute("/")({
  beforeLoad: () => {
    throw redirect({ to: "/erp", replace: true })
  },
})
