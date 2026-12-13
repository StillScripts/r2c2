import { Head } from "@inertiajs/react"
import type { ReactNode } from "react"

import { LoftView } from "@/components/loft-view"
import { Wordmark } from "@/components/wordmark"
import type { View } from "@/types"

interface PageShellProps {
  title: string
  view?: View
  headerEnd?: ReactNode
  /** Where the wordmark goes: the Loft's home, or the public home page for guests. */
  home?: "/" | "/home"
  children: ReactNode
}

/** A page over the view: the wordmark header, then the content centred below it. */
export function PageShell({
  title,
  view,
  headerEnd,
  home,
  children,
}: PageShellProps) {
  return (
    <>
      <Head title={title} />
      <LoftView view={view} />

      <div className="flex min-h-dvh flex-col px-4 pt-5 pb-6 md:px-6 md:pt-[22px]">
        <header className="flex items-center justify-between gap-3">
          <Wordmark href={home} />
          {headerEnd}
        </header>
        <main className="flex flex-1 flex-col items-center justify-center gap-7 py-10 text-center">
          {children}
        </main>
      </div>
    </>
  )
}
