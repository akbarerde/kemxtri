//  @ts-check

import { config } from "@workspace/eslint-config"

export default [
  ...config,
  {
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [
            {
              name: "@tauri-apps/api/core",
              message:
                "Call the generated commands from src/lib/ipc/ instead of invoking Tauri directly.",
            },
          ],
        },
      ],
    },
  },
  {
    // The typed IPC layer is the only place allowed to talk to Tauri.
    files: ["src/lib/ipc/**"],
    rules: {
      "no-restricted-imports": "off",
    },
  },
  {
    ignores: [
      "src/routeTree.gen.ts",
      "src/lib/ipc/bindings.ts",
      // Static files served as-is (plain browser scripts, not part of the TS project).
      "public/**",
    ],
  },
]
