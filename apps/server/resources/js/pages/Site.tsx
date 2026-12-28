import { Link } from "@inertiajs/react"
import { buttonVariants } from "@workspace/ui/components/button"
import { ArrowLeft, ChevronRight } from "lucide-react"

import { MediaLibrary, type MediaSummary } from "@/components/media-library"
import { LivePill, MovedNote, Time } from "@/components/page-status"
import { SharedParts, type PartSummary } from "@/components/shared-parts"
import { SiteDomains, type DomainSummary } from "@/components/site-domains"
import type { SiteSummary } from "@/components/your-sites"
import { PageShell } from "@/layouts/page-shell"
import type { PageSummary, View } from "@/types"

/** A site's pages and shared parts, read-only: assistants make and change them (ADR-032). Its media library
 * takes uploads, for assistants that can't send files (ADR-043), and owners manage its domains
 * here as well as over MCP (ADR-044). */
export default function Site({
  view,
  site,
  pages,
  parts,
  media,
  domains,
  host,
}: {
  view: View
  site: SiteSummary
  pages: PageSummary[]
  parts: PartSummary[]
  media: MediaSummary[]
  domains: DomainSummary[]
  host: string
}) {
  const back = (
    <Link
      href="/home"
      className={buttonVariants({ variant: "glass", size: "pill" })}
    >
      <ArrowLeft strokeWidth={1.8} />
      Home
    </Link>
  )

  return (
    <PageShell title={site.name} view={view} headerEnd={back}>
      <h1 className="max-w-full font-serif text-[44px] leading-[0.95] tracking-[-0.01em] break-words text-on-view md:text-[68px]">
        {site.name}
      </h1>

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
              <li key={page.path}>
                <Link
                  href={`/sites/${site.slug}/pages/${page.slug}`}
                  className="-mx-2 flex items-center gap-3 rounded-2xl px-2 py-3 transition-colors outline-none hover:bg-fill-1 focus-visible:ring-3 focus-visible:ring-ring/30"
                >
                  <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="truncate font-medium">{page.title}</span>
                    <span className="truncate font-mono text-xs text-muted-foreground">
                      {page.path}
                    </span>
                    <MovedNote page={page} />
                    <span className="text-xs text-muted-foreground">
                      Changed <Time value={page.updated_at} />
                    </span>
                  </div>
                  <LivePill live={page.live} />
                  <ChevronRight
                    aria-hidden="true"
                    strokeWidth={1.8}
                    className="size-4 shrink-0 text-muted-foreground"
                  />
                </Link>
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

      <SharedParts parts={parts} />

      <MediaLibrary
        slug={site.slug}
        host={host}
        media={media}
        canDelete={site.role === "owner"}
      />

      <SiteDomains
        slug={site.slug}
        domains={domains}
        canManage={site.role === "owner"}
      />
    </PageShell>
  )
}
