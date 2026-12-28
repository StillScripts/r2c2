import { Link } from "@inertiajs/react"
import { buttonVariants } from "@workspace/ui/components/button"
import { ArrowLeft, Eye } from "lucide-react"

import { LivePill, MovedNote, Time } from "@/components/page-status"
import type { SiteSummary } from "@/components/your-sites"
import { PageShell } from "@/layouts/page-shell"
import type { PageSummary, ReleaseSummary, View } from "@/types"

/** A page and its history: each time it went live or offline. Read-only (ADR-036). */
export default function Page({
  view,
  site,
  page,
  releases,
}: {
  view: View
  site: SiteSummary
  page: PageSummary
  releases: ReleaseSummary[]
}) {
  const back = (
    <Link
      href={`/sites/${site.slug}`}
      className={buttonVariants({ variant: "glass", size: "pill" })}
    >
      <ArrowLeft strokeWidth={1.8} />
      <span className="max-w-40 truncate">{site.name}</span>
    </Link>
  )

  return (
    <PageShell title={page.title} view={view} headerEnd={back}>
      <div className="flex max-w-full flex-col items-center gap-3">
        <h1 className="max-w-full font-serif text-[44px] leading-[0.95] tracking-[-0.01em] break-words text-on-view md:text-[68px]">
          {page.title}
        </h1>
        <div className="flex max-w-full flex-wrap items-center justify-center gap-2 text-on-view">
          <span className="truncate font-mono text-sm">{page.path}</span>
          <LivePill live={page.live} />
        </div>
        <a
          href={`/sites/${site.slug}/pages/${page.slug}/preview`}
          target="_blank"
          rel="noopener"
          className={buttonVariants({ variant: "glass", size: "pill" })}
        >
          <Eye strokeWidth={1.8} />
          Preview draft
        </a>
        <p className="text-on-view/70 max-w-md text-center text-xs">
          Opens the saved draft on the site’s own address. Anyone with the link
          can see it; search engines won’t.
        </p>
      </div>

      <section
        aria-labelledby="history-heading"
        className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
      >
        <div className="flex flex-col gap-1">
          <h2 id="history-heading" className="font-serif text-2xl">
            History
          </h2>
          <MovedNote page={page} />
        </div>

        {releases.length > 0 ? (
          <ol className="flex flex-col divide-y divide-white/10">
            {releases.map((release, index) => (
              <li
                key={`${release.at}-${index}`}
                className="flex flex-col gap-0.5 py-3"
              >
                <span className="font-medium">
                  {release.version
                    ? `Published “${release.title}”`
                    : "Taken offline"}
                </span>
                <span className="truncate text-xs text-muted-foreground">
                  <span className="font-mono">{release.path}</span>
                  {release.version && (
                    <>
                      {" · version "}
                      <span className="font-mono">{release.version}</span>
                    </>
                  )}
                </span>
                {release.part && (
                  <span className="text-xs text-muted-foreground">
                    Updated with the shared part “{release.part}”
                  </span>
                )}
                <span className="text-xs text-muted-foreground">
                  <Time value={release.at} />
                  {release.by && ` by ${release.by}`}
                </span>
              </li>
            ))}
          </ol>
        ) : (
          <p className="text-[15px] leading-normal text-muted-foreground">
            Not published yet. Ask your assistant to publish it when it’s ready.
          </p>
        )}
      </section>
    </PageShell>
  )
}
