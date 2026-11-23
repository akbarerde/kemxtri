//  @ts-check

import { tanstackConfig } from "@tanstack/eslint-config"

export default [
  ...tanstackConfig,
  {
    rules: {
      "import/no-cycle": "off",
      "import/order": "off",
      "import/consistent-type-specifier-style": "off",
      "sort-imports": "off",
      "@typescript-eslint/array-type": "off",
      "@typescript-eslint/require-await": "off",
      "pnpm/json-enforce-catalog": "off",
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
      "eslint.config.js",
      ".prettierrc",
      "src/routeTree.gen.ts",
      "src/lib/ipc/bindings.ts",
      // Static files served as-is (plain browser scripts, not part of the TS project).
      "public/**",
    ],
  },
]
