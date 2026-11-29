//  @ts-check

import { config } from "@workspace/eslint-config"

export default [
  ...config,
  { ignores: ["public/**", "src/server/protocol.gen.ts"] },
]
