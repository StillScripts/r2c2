import { LivePill, Time } from "@/components/page-status"

/** A shared part without its HTML (`PartSummary`). */
export type PartSummary = {
  name: string
  live: boolean
  unpublished_changes: boolean
  /** Where each live page that uses it is served. */
  live_on: string[]
  updated_at: string
}

const usedOn = ({ live_on: { length } }: PartSummary) =>
  length === 0
    ? "Not on a live page"
    : `On ${length} live ${length === 1 ? "page" : "pages"}`

/** A site's shared parts, read-only: assistants make and change them (ADR-047). */
export function SharedParts({ parts }: { parts: PartSummary[] }) {
  if (parts.length === 0) return null

  return (
    <section
      aria-labelledby="parts-heading"
      className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
    >
      <div className="flex flex-col gap-1">
        <h2 id="parts-heading" className="font-serif text-2xl">
          Shared parts
        </h2>
        <p className="text-[15px] leading-normal text-muted-foreground">
          Publishing a change to one updates every live page that uses it.
        </p>
      </div>

      <ul className="flex flex-col divide-y divide-white/10">
        {parts.map((part) => (
          <li key={part.name} className="flex items-center gap-3 py-3">
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="truncate font-medium">{part.name}</span>
              <span className="text-xs text-muted-foreground">
                {usedOn(part)}
                {part.live &&
                  part.unpublished_changes &&
                  " · unpublished changes"}
              </span>
              <span className="text-xs text-muted-foreground">
                Changed <Time value={part.updated_at} />
              </span>
            </div>
            <LivePill live={part.live} />
          </li>
        ))}
      </ul>
    </section>
  )
}
