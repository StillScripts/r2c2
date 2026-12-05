import type { PageSummary } from "@/types"

export const dateTime = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
})

/** A date and time as the Loft shows them. */
export function Time({ value }: { value: string }) {
  return <time dateTime={value}>{dateTime.format(new Date(value))}</time>
}

/** Live or Draft. */
export function LivePill({ live }: { live: boolean }) {
  return (
    <span
      className={
        live
          ? "shrink-0 rounded-full bg-lamp-tint px-2.5 py-1 text-xs text-lamp-text"
          : "shrink-0 rounded-full bg-fill-1 px-2.5 py-1 text-xs text-muted-foreground"
      }
    >
      {live ? "Live" : "Draft"}
    </span>
  )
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
