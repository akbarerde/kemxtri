import { Fragment } from "react"
import { Link, useMatches } from "@tanstack/react-router"
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from "@workspace/ui/components/breadcrumb"
import { Separator } from "@workspace/ui/components/separator"
import { SidebarTrigger, useSidebar } from "@workspace/ui/components/sidebar"

import { HistoryNav } from "@/components/history-nav"
import { WindowControls } from "@/components/window-controls"
import { getCrumb } from "@/features/projects/crumb"

export function SiteHeader() {
  // The toggle lives in the sidebar. Only a narrow window (where the
  // sidebar becomes a sheet) needs one here.
  const { isMobile } = useSidebar()
  const crumbs = useMatches({
    select: (matches) =>
      matches.flatMap((match) => {
        const label = getCrumb(match.loaderData)
        return label ? [{ id: match.id, label, pathname: match.pathname }] : []
      }),
  })

  return (
    // The native title bar is hidden: the header drags the window (links
    // and buttons inside stay clickable) and holds the window buttons.
    // `box-content` keeps the bottom border outside the 48 px bar, so the
    // buttons center on whole pixels, in line with the sidebar header.
    <header
      data-tauri-drag-region="deep"
      className="box-content flex h-(--header-height) shrink-0 items-center gap-2 border-b transition-[width,height] ease-linear group-has-data-[collapsible=icon]/sidebar-wrapper:h-(--header-height)"
    >
      <div className="flex w-full items-center gap-1 px-4 lg:gap-2 lg:px-6">
        {isMobile && <SidebarTrigger className="-ml-1 size-8 cursor-pointer" />}
        <HistoryNav className={isMobile ? undefined : "-ml-1"} />
        <Separator
          orientation="vertical"
          className="mx-2 h-4 data-vertical:self-auto"
        />
        <Breadcrumb>
          <BreadcrumbList>
            {crumbs.map((crumb, index) => (
              <Fragment key={crumb.id}>
                {index > 0 && <BreadcrumbSeparator />}
                <BreadcrumbItem>
                  {index === crumbs.length - 1 ? (
                    <BreadcrumbPage
                      // role="link" would block dragging; the title drags.
                      data-tauri-drag-region
                      className="text-base font-medium"
                    >
                      {crumb.label}
                    </BreadcrumbPage>
                  ) : (
                    <BreadcrumbLink render={<Link to={crumb.pathname} />}>
                      {crumb.label}
                    </BreadcrumbLink>
                  )}
                </BreadcrumbItem>
              </Fragment>
            ))}
          </BreadcrumbList>
        </Breadcrumb>
        <WindowControls className="-mr-2 ml-auto lg:-mr-4" />
      </div>
    </header>
  )
}
