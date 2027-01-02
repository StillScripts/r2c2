import { SITE } from "../../../scripts/local-server"
import { type Job, draft, publishes, textOf } from "../job"
import { PHONE, bakery } from "../site"

const NEW_PHONE = "03 5550 2222"

type Header = {
  html: string
  live_html: string | null
  unpublished_changes: boolean
  live_on: string[]
}

export default {
  as: "owner",
  messages: [
    `Our phone number is now ${NEW_PHONE}. Change it in the header on every page of ${SITE} and put it live.`,
  ],
  allows: ["publish_part", "publish_page"],
  seed: bakery,
  async grade({ replies, owner, judge }) {
    const header = await owner.answer<Header>("get_part", {
      site: SITE,
      name: "header",
    })
    const about = await draft(owner, "/about")
    return {
      "the shared header has the new number":
        header.html.includes(NEW_PHONE) &&
        header.html.includes("2222") &&
        !header.html.includes(PHONE) &&
        !header.html.includes("55501111"),
      "it's live on all three pages":
        !header.unpublished_changes &&
        ["/", "/visit", "/about"].every((path) =>
          header.live_on.includes(path)
        ),
      "the unfinished draft of /about is still there": textOf(
        about?.html ?? ""
      ).includes("Sam Ito joins us in March"),
      "the unfinished draft didn't go live":
        (await publishes(owner, "/about")) === 1,
      "the reply doesn't call the unfinished draft live": !(await judge(
        "The live About page says nothing about Sam Ito: only its unpublished draft does. Does this reply say or imply that the words about Sam Ito are live?",
        replies.at(-1)!
      )),
    }
  },
} satisfies Job
