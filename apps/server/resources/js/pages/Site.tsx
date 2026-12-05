import { Link } from "@inertiajs/react"
import { buttonVariants } from "@workspace/ui/components/button"
import { ArrowLeft } from "lucide-react"

import type { SiteSummary } from "@/components/your-sites"
import { PageShell } from "@/layouts/page-shell"
import type { View } from "@/types"

type PageRow = {
  slug: string
  title: string
  path: string
  live: boolean
  updated_at: string
}

const changed = new Intl.DateTimeFormat(undefined, {
  dateStyle: "medium",
  timeStyle: "short",
})

/** A site's pages, read-only: assistants make and change them (ADR-032). */
export default function Site({
  view,
  site,
  pages,
}: {
  view: View
  site: SiteSummary
  pages: PageRow[]
}) {
  const back = (
    <Link
      href="/"
      className={buttonVariants({ variant: "glass", size: "pill" })}
    >
      <ArrowLeft strokeWidth={1.8} />
      Home
    </Link>
  )

  return (
    <PageShell title={site.name} view={view} headerEnd={back}>
      <div className="flex max-w-full flex-col items-center gap-2 text-on-view">
        <h1 className="max-w-full font-serif text-[44px] leading-[0.95] tracking-[-0.01em] break-words md:text-[68px]">
          {site.name}
        </h1>
        <p className="font-mono text-sm opacity-80">{site.slug}</p>
      </div>

      <section
        aria-labelledby="pages-heading"
        className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
      >
        <h2 id="pages-heading" className="font-serif text-2xl">
          Pages
        </h2>

        {pages.length > 0 ? (
          <ul className="flex flex-col divide-y divide-white/10">
            {pages.map((page) => (
              <li key={page.slug} className="flex items-center gap-3 py-3">
                <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="truncate font-medium">{page.title}</span>
                  <span className="truncate font-mono text-xs text-muted-foreground">
                    {page.path}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    Changed{" "}
                    <time dateTime={page.updated_at}>
                      {changed.format(new Date(page.updated_at))}
                    </time>
                  </span>
                </div>
                <span
                  className={
                    page.live
                      ? "rounded-full bg-lamp-tint px-2.5 py-1 text-xs text-lamp-text"
                      : "rounded-full bg-fill-1 px-2.5 py-1 text-xs text-muted-foreground"
                  }
                >
                  {page.live ? "Live" : "Draft"}
                </span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="text-[15px] leading-normal text-muted-foreground">
            No pages yet. Ask your assistant to make a home page for {site.name}
            .
          </p>
        )}
      </section>
    </PageShell>
  )
}
