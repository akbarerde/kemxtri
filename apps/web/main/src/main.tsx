import { createRoot } from "react-dom/client"
import { App } from "./app"
import "@workspace/ui/globals.css"

const root = document.getElementById("root")
if (!root) throw new Error("Missing marketplace root")
createRoot(root).render(<App />)
