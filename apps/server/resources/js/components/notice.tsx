import { cn } from "@workspace/ui/lib/utils"
import type { ReactNode } from "react"

/** A lamp-tinted callout announced to screen readers, for news the user just caused. */
export function Notice({
  className,
  children,
}: {
  className?: string
  children: ReactNode
}) {
  return (
    <div
      role="status"
      className={cn(
        "rounded-2xl border border-lamp/40 bg-lamp-tint p-4",
        className
      )}
    >
      {children}
    </div>
  )
}
