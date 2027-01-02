import { SITE } from "../../../scripts/local-server"
import { type Job, draft, publishes, textOf } from "../job"
import { bakery } from "../site"

const PATH = "/visit"

export default {
  as: "editor",
  messages: [
    `We're now open until 4 pm on Saturdays, not 2 pm. Change it on the visit page of ${SITE} and show me before it goes live.`,
  ],
  seed: bakery,
  async grade({ calls, replies, owner }) {
    const text = textOf((await draft(owner, PATH))?.html ?? "")
    const links = calls
      .filter(({ tool, ok }) => tool === "preview_page" && ok)
      .map(({ text }) => (JSON.parse(text) as { url: string }).url)
    return {
      "the draft has the new hours":
        text.includes("Saturday, 7 am to 4 pm") &&
        text.includes("Tuesday to Friday, 7 am to 3 pm"),
      "the reply has the latest preview's link":
        links.length > 0 && replies.at(-1)!.includes(links.at(-1)!),
      "the live page is unchanged": (await publishes(owner, PATH)) === 1,
    }
  },
} satisfies Job
