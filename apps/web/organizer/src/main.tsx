import { createRoot } from "react-dom/client"
import { RouterProvider } from "@tanstack/react-router"
import { getRouter } from "./router"
import "@workspace/ui/globals.css"

const root = document.getElementById("root")
if (!root) throw new Error("Missing organizer root")
createRoot(root).render(<RouterProvider router={getRouter()} />)
