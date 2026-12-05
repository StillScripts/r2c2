export type View = "harbour" | "coast" | "alps"

/** Props `HandleInertiaRequests::share` gives every page. */
export type SharedProps = {
  name: string
  status: string | null
  user: { name: string; email: string } | null
}
