export type SiteSummary = {
  name: string
  slug: string
  role: "owner" | "editor"
}

/** The sites the user can work on, which they make and change through an assistant. */
export function YourSites({ sites }: { sites: SiteSummary[] }) {
  return (
    <section
      aria-labelledby="sites-heading"
      className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
    >
      <h2 id="sites-heading" className="font-serif text-2xl">
        Your sites
      </h2>

      {sites.length > 0 ? (
        <ul className="flex flex-col divide-y divide-white/10">
          {sites.map((site) => (
            <li key={site.slug} className="flex items-center gap-3 py-3">
              <div className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-medium">{site.name}</span>
                <span className="truncate font-mono text-xs text-muted-foreground">
                  {site.slug}
                </span>
              </div>
              <span className="rounded-full bg-fill-1 px-2.5 py-1 text-xs text-muted-foreground capitalize">
                {site.role}
              </span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-[15px] leading-normal text-muted-foreground">
          No sites yet. Connect an assistant below and ask it to make one.
        </p>
      )}
    </section>
  )
}
