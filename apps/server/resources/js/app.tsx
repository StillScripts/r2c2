import "../css/app.css"
import { createInertiaApp, router } from "@inertiajs/react"

void createInertiaApp({
  serverHead: true,
  title: (title) => (title ? `${title} · The Loft` : "The Loft"),
  progress: {
    color: "#ffc46b",
  },
})

if (import.meta.env.DEV && typeof document !== "undefined") {
  document.addEventListener("laravel:restarted", (event) => {
    event.preventDefault()
    router.reload()
  })
}
