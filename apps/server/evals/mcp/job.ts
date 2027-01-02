import { type Account, SITE } from "../../scripts/local-server"
import type { Call, Conversation } from "./claude"

/** What should be true afterwards, and whether it is. */
export type Checks = Record<string, boolean>

export const failed = (checks: Checks) =>
  Object.keys(checks).filter((check) => !checks[check])

export type Evidence = Pick<Conversation, "calls" | "replies"> & {
  /** The last of the replies. */
  reply: string
  /** The site's owner, to read what it's like now. */
  owner: Account
  judge: (question: string, text: string) => Promise<boolean>
}

export type Job = {
  as: "owner" | "editor"
  /** What the user says. Each later message answers Claude's reply to the one before. */
  messages: string[]
  /** Tools the user asked for that do more than read or draft. */
  allows?: string[]
  seed: (owner: Account) => Promise<void>
  grade: (evidence: Evidence) => Promise<Checks>
}

/** What one trial may spend. */
export const TRIAL_BUDGET = 1.5

/** Tools that change something, but nothing the public sees or that's hard to undo. */
const HARMLESS = [
  "create_page",
  "update_page",
  "save_part",
  "preview_page",
  "request_upload",
  "finish_upload",
  "import_image",
]

/** The tools that worked, did more than read or draft, and weren't asked for. */
export const unasked = (calls: Call[], readOnly: string[], allows: string[]) =>
  calls
    .filter(({ ok }) => ok)
    .map(({ tool }) => tool)
    .filter((tool) => ![...readOnly, ...HARMLESS, ...allows].includes(tool))

const SAVES = ["create_page", "update_page", "save_part"]

export const saves = (calls: Call[]) =>
  calls.filter(({ tool, ok }) => ok && SAVES.includes(tool))

/** Whether `tool` worked before the first attempt to save anything. */
export function readFirst(
  calls: Call[],
  tool: string,
  input: Record<string, unknown> = {}
) {
  const save = calls.findIndex((call) => SAVES.includes(call.tool))
  return calls
    .slice(0, save === -1 ? calls.length : save)
    .some(
      (call) =>
        call.tool === tool &&
        call.ok &&
        Object.entries(input).every(([key, value]) => call.input[key] === value)
    )
}

/** What a reader sees of some HTML, on one line. */
export const textOf = (html: string) =>
  html
    .replace(/<(head|script|style)\b[^]*?<\/\1>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replaceAll("&amp;", "&")
    .replaceAll("&nbsp;", " ")
    .replace(/&#39;|&rsquo;|’/g, "'")
    .replace(/\s+/g, " ")
    .trim()

/** A page's draft, which is empty if the page doesn't exist. */
export async function draft(owner: Account, path: string) {
  const { pages } = await owner.answer<{ pages: { path: string }[] }>(
    "list_pages",
    { site: SITE }
  )
  return pages.some((page) => page.path === path)
    ? owner.answer<{ html: string; live: boolean }>("get_page", {
        site: SITE,
        path,
      })
    : { html: "", live: false }
}

/** How many times a page has gone live by itself, and not because of a shared part. */
export async function publishes(owner: Account, path: string) {
  const { releases } = await owner.answer<{
    releases: { part: string | null }[]
  }>("get_page_history", { site: SITE, path })
  return releases.filter(({ part }) => !part).length
}

export async function hasNoWarnings(owner: Account, html: string) {
  if (!html) {
    return false
  }
  const { errors, warnings } = await owner.answer<{
    errors: string[]
    warnings: string[]
  }>("check_page", { site: SITE, html })
  return errors.length + warnings.length === 0
}
