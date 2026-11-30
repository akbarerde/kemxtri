import { Channel } from "@tauri-apps/api/core"

import { commands } from "./bindings"
import type {
  GenerateProgressDto,
  GenerateResultDto,
  ScopeDto,
  SheetRangeDto,
} from "./bindings"

/**
 * Runs Generate, calling `onProgress` after each sheet. `sheets` is the
 * range a reprint prints (as printed). Rejects with the command's error
 * (for example when files exist or the run is cancelled).
 */
export function generateWithProgress(
  wristbandId: string,
  folder: string,
  scope: ScopeDto,
  sheets: SheetRangeDto | null,
  overwrite: boolean,
  onProgress: (progress: GenerateProgressDto) => void
): Promise<GenerateResultDto> {
  const channel = new Channel<GenerateProgressDto>()
  channel.onmessage = onProgress
  return commands.generate(
    wristbandId,
    folder,
    scope,
    sheets,
    overwrite,
    channel
  )
}
