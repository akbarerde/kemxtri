//  @ts-check

import { tanstackConfig } from "@tanstack/eslint-config"
import pnpm from "eslint-plugin-pnpm"

/**
 * ESLint for every workspace: TanStack's config without the rules this
 * repository leaves to Prettier and review, plus the pnpm rules that keep
 * each `package.json` on the workspace catalog. A workspace's
 * `eslint.config.js` spreads it first and adds its own entries after.
 *
 * @type {import("eslint").Linter.Config[]}
 */
export const config = [
  ...tanstackConfig,
  {
    rules: {
      "import/no-cycle": "off",
      "import/order": "off",
      "import/consistent-type-specifier-style": "off",
      "sort-imports": "off",
      "@typescript-eslint/array-type": "off",
      "@typescript-eslint/require-await": "off",
    },
  },
  ...pnpm.configs.json,
  {
    ignores: ["eslint.config.js", ".prettierrc"],
  },
]
