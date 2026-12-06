import { createRoot } from "react-dom/client"
import VerificationFixturePage from "@/features/verification/fixture-page"
import "@workspace/ui/globals.css"
import "@/app.css"

const root = document.getElementById("root")
if (!root) throw new Error("Missing verification fixture root")

createRoot(root).render(<VerificationFixturePage />)
