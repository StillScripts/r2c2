export type View = "harbour" | "coast" | "alps"

/** Props `HandleInertiaRequests::share` gives every page. */
export type SharedProps = {
  user: { name: string; email: string } | null
}
