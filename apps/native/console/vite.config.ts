import { defineConfig } from "vite"
import { tanstackRouter } from "@tanstack/router-plugin/vite"
import viteReact from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

const tauriDebug = !!process.env.TAURI_ENV_DEBUG

const config = defineConfig({
  resolve: { tsconfigPaths: true },
  plugins: [
    tanstackRouter({ target: "react", autoCodeSplitting: true }),
    viteReact(),
    tailwindcss(),
  ],
  // Tauri: keep Rust errors visible and serve on the fixed devUrl port.
  clearScreen: false,
  server: {
    port: 3004,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: {
    // WebView2 (Chromium) on Windows.
    target: "chrome105",
    minify: tauriDebug ? false : "esbuild",
    sourcemap: tauriDebug,
  },
})

export default config
