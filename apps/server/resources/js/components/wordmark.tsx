import { Link } from "@inertiajs/react"
import { buttonVariants } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"

/** The Loft mark: a roof, walls and a four-pane window, in lamp. */
export function LoftMark({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className={className}
    >
      <path d="M3 11.5L12 4l9 7.5" />
      <path d="M6 9.5V20h12V9.5" />
      <path d="M10 12h4v4h-4zM12 12v4M10 14h4" />
    </svg>
  )
}

/** The wordmark pill that leads every header, linking to the Loft's home or, for guests, the public home page. */
export function Wordmark({ href = "/home" }: { href?: "/" | "/home" }) {
  const className = cn(
    buttonVariants({ variant: "glass", size: "pill" }),
    "gap-2.5 pl-3"
  )
  const content = (
    <>
      <LoftMark className="size-6 text-lamp" />
      <span className="font-serif text-2xl leading-none">The Loft</span>
    </>
  )

  // The public home page is a plain server-rendered page, not an Inertia one, so it needs a full load.
  return href === "/" ? (
    <a href={href} className={className}>
      {content}
    </a>
  ) : (
    <Link href={href} className={className}>
      {content}
    </Link>
  )
}
