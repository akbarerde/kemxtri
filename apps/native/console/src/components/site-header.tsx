import { SidebarTrigger, useSidebar } from "@workspace/ui/components/sidebar"

import { HistoryNav } from "@/components/history-nav"
import { LanguageMenu } from "@/components/language-menu"
import { ThemeToggle } from "@/components/theme-toggle"
import { WindowControls } from "@/components/window-controls"

export function SiteHeader() {
  // The toggle lives in the sidebar. Only a narrow window (where the
  // sidebar becomes a sheet) needs one here.
  const { isMobile } = useSidebar()

  return (
    // The native title bar is hidden: the header drags the window (buttons
    // inside stay clickable) and holds the window buttons.
    // `box-content` keeps the bottom border outside the 48 px bar, so the
    // buttons center on whole pixels, in line with the sidebar header.
    <header
      data-tauri-drag-region="deep"
      className="box-content flex h-(--header-height) shrink-0 items-center gap-2 border-b transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-(--header-height)"
    >
      <div className="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
        {isMobile && <SidebarTrigger className="-ml-1 size-8 cursor-pointer" />}
        <HistoryNav className={isMobile ? undefined : "-ml-1"} />
        <div className="-mr-2 ml-auto flex items-center gap-4 lg:-mr-4">
          <div className="flex items-center gap-1">
            <LanguageMenu />
            <ThemeToggle />
          </div>
          <WindowControls />
        </div>
      </div>
    </header>
  )
}
