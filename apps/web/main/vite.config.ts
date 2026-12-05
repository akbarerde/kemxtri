import { defineConfig } from "vite"
import { tanstackStart } from "@tanstack/react-start/plugin/vite"
import viteReact from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

export default defineConfig({
  resolve: { tsconfigPaths: true },
  plugins: [
    tailwindcss(),
    tanstackStart({
      spa: { enabled: true, prerender: { outputPath: "/index.html" } },
    }),
    viteReact(),
  ],
  server: {
    proxy: {
      "/api": {
        target: process.env.KEMXTRI_DEV_SERVER ?? "http://127.0.0.1:8080",
        changeOrigin: false,
        configure(proxy) {
          // Vite logs the request URL after this handler on proxy failures.
          proxy.on("error", (_error, request) => {
            if (request.url) request.url = request.url.split("?", 1)[0]
          })
        },
      },
    },
  },
})
