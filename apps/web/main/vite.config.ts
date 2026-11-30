import { defineConfig } from "vite"
import viteReact from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

export default defineConfig({
  resolve: { tsconfigPaths: true },
  plugins: [tailwindcss(), viteReact()],
  server: {
    proxy: {
      "/api": process.env.KEMXTRI_DEV_SERVER ?? "http://127.0.0.1:8080",
    },
  },
})
