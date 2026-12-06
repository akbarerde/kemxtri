import { SignInPage } from "@kemxtri/auth-client/session"

import { WindowControls } from "@/components/window-controls"

/**
 * What the window shows while nobody is signed in: the window buttons (the
 * native title bar is hidden) over the sign-in page.
 */
export function SignInShell() {
  return (
    <div className="flex h-svh flex-col bg-background">
      <header
        data-tauri-drag-region="deep"
        className="flex h-12 shrink-0 items-center justify-end border-b px-2"
      >
        <WindowControls />
      </header>
      <main className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <SignInPage />
      </main>
    </div>
  )
}
