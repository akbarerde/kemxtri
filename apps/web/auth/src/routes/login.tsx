import { createFileRoute } from "@tanstack/react-router"
import { AuthApps } from "./index"

export const Route = createFileRoute("/login")({ component: AuthApps })
