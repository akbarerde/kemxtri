// @ts-check

import { config } from "@kemxtri/eslint-config"

export default [
  ...config,
  { ignores: ["src/generated/**", "src/rpc/commands.gen.ts", "dist/**"] },
]
