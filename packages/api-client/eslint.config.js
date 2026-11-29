// @ts-check

import { config } from "@workspace/eslint-config"

export default [...config, { ignores: ["dist/**", "src/commands.gen.ts"] }]
