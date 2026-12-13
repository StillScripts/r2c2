import { cn } from "@workspace/ui/lib/utils"
import type { ReactNode } from "react"

import type { PageSummary } from "@/types"

export const dateTime = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
})

/** A date and time as the Loft shows them. */
export function Time({ value }: { value: string }) {
  return <time dateTime={value}>{dateTime.format(new Date(value))}</time>
}

/** A short status beside a row: lamp-tinted when `lit`, muted otherwise. */
export function StatusPill({
  lit,
  children,
}: {
  lit: boolean
  children: ReactNode
}) {
  return (
    <span
      className={cn(
        "shrink-0 rounded-full px-2.5 py-1 text-xs",
        lit ? "bg-lamp-tint text-lamp-text" : "bg-fill-1 text-muted-foreground"
      )}
    >
      {children}
    </span>
  )
}

/** Live or Draft. */
export function LivePill({ live }: { live: boolean }) {
  return <StatusPill lit={live}>{live ? "Live" : "Draft"}</StatusPill>
}

/** Where a moved page is still served until it's next published, or nothing. */
export function MovedNote({ page }: { page: PageSummary }) {
  if (!page.live_path || page.live_path === page.path) return null
  return (
    <span className="text-xs text-muted-foreground">
      Still live at <span className="font-mono">{page.live_path}</span> until
      published
    </span>
  )
}
