import { useEffect, useState } from "react"
import { cn } from "@workspace/ui/lib/utils"

export interface SectionNavItem {
  /** The section element's id. */
  id: string
  label: string
}

/**
 * The id of the section nearest the top of the window. `idsKey` is the
 * ids joined by "|", so a new array each render doesn't re-observe.
 */
function useActiveSection(idsKey: string) {
  const [active, setActive] = useState(() => idsKey.split("|")[0])

  useEffect(() => {
    const ids = idsKey.split("|")
    const elements = ids
      .map((id) => document.getElementById(id))
      .filter((element) => element !== null)
    const visible = new Map<string, boolean>()
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          visible.set(entry.target.id, entry.isIntersecting)
        }
        const first = ids.find((id) => visible.get(id))
        if (first) setActive(first)
      },
      // A section counts once it reaches the top third of the window.
      { rootMargin: "0px 0px -66% 0px" }
    )
    for (const element of elements) observer.observe(element)
    return () => observer.disconnect()
  }, [idsKey])

  return active
}

/**
 * A page's section list: sticky beside the content, the current section
 * marked. Scrolls without touching the URL.
 */
export function SectionNav({
  title,
  items,
  className,
}: {
  title: string
  items: ReadonlyArray<SectionNavItem>
  className?: string
}) {
  const active = useActiveSection(items.map((item) => item.id).join("|"))

  return (
    <nav aria-label={title} className={cn("flex flex-col gap-1", className)}>
      <p className="px-3 pb-1 text-xs font-medium text-muted-foreground">
        {title}
      </p>
      {items.map((item) => (
        <a
          key={item.id}
          href={`#${item.id}`}
          aria-current={item.id === active ? "location" : undefined}
          className="rounded-md px-3 py-1.5 text-sm text-muted-foreground transition-colors hover:bg-muted hover:text-foreground aria-[current=location]:bg-muted aria-[current=location]:font-medium aria-[current=location]:text-foreground"
          onClick={(event) => {
            event.preventDefault()
            document
              .getElementById(item.id)
              ?.scrollIntoView({ behavior: "smooth", block: "start" })
          }}
        >
          {item.label}
        </a>
      ))}
    </nav>
  )
}
