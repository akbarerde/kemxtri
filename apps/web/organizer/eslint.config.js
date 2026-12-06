//  @ts-check

import { config } from "@kemxtri/eslint-config"

export default [
  ...config,
  { ignores: ["public/**", "src/lib/protocol.gen.ts"] },
]
