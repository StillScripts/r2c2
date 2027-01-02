export type View = "harbour" | "coast" | "alps"

/** Props `HandleInertiaRequests::share` gives every page. */
export type SharedProps = {
  user: { name: string; email: string; is_admin: boolean } | null
}

/** A page without its HTML (`PageSummary`). */
export type PageSummary = {
  slug: string
  path: string
  title: string
  live: boolean
  /** Where the live version is served; differs from `path` after a move, until the next publish. */
  live_path: string | null
  /** Null when it isn't known, until the next publish. */
  unpublished_changes: boolean | null
  updated_at: string
}

/** When a page went live or offline (`ReleaseSummary`). */
export type ReleaseSummary = {
  at: string
  by: string | null
  path: string
  /** The version's hash; null when the page went offline. */
  version: string | null
  title: string | null
  /** The shared part whose change rebuilt the page, if that's why. */
  part: string | null
}
