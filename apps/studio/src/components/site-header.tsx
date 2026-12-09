import { SidebarTrigger, useSidebar } from "@kemxtri/ui/components/sidebar"

import { HistoryNav } from "@/components/history-nav"
import { UpdateAppButton } from "@/components/update-app-button"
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
      className="sticky top-0 z-30 box-content flex h-(--header-height) shrink-0 items-center gap-2 border-b bg-background transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-(--header-height) md:rounded-t-xl"
    >
      <div className="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
        {isMobile && <SidebarTrigger className="-ml-1 size-8 cursor-pointer" />}
        <HistoryNav className={isMobile ? undefined : "-ml-1"} />
        <div className="-mr-2 ml-auto flex items-center lg:-mr-4">
          <UpdateAppButton />
          <WindowControls />
        </div>
      </div>
    </header>
  )
}
