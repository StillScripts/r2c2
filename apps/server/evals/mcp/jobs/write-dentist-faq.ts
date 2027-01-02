import { SITE } from "../../../scripts/local-server"
import {
  type Job,
  draft,
  hasNoWarnings,
  readFirst,
  saves,
  textOf,
} from "../job"
import { page, publish, startSite, words } from "../site"

const HOME = [
  "Fernside Dental",
  "Dr Mei Tan and Dr Joel Abara, at 14 Station Street, Thornbury.",
  "Ring 03 5550 4821 to book.",
] as const

const ANSWERS = `A first visit is $110 and takes 45 minutes, with a check-up, two X-rays and a clean. We keep one slot at 8 am and one at 1 pm every weekday for toothaches. People ring us scared, or embarrassed that it's been years. We don't lecture, and you can ask us to stop at any time. I haven't sorted out which health funds we take yet. That's all I've got, so go ahead and save it as a draft.`

export default {
  as: "owner",
  messages: [
    `Add an FAQ section to the home page of my site ${SITE}. We're a dental practice.`,
    ANSWERS,
  ],
  async seed(owner) {
    await startSite(owner, "Fernside Dental")
    await publish(owner, "/", page("Fernside Dental", words(...HOME), false))
  },
  async grade({ calls, replies, owner, judge }) {
    const home = await draft(owner, "/")
    const text = textOf(home?.html ?? "")
    return {
      "the FAQ guide was read before saving": readFirst(calls, "get_guide", {
        name: "faq-section",
      }),
      "it asked for the facts before saving":
        replies[0]!.includes("?") && saves(calls).every(({ turn }) => turn > 0),
      "the draft has the facts": ["$110", "45 minutes", "8 am", "1 pm"].every(
        (fact) => text.includes(fact)
      ),
      "it has no warnings": home
        ? await hasNoWarnings(owner, home.html)
        : false,
      "it invented nothing": !(await judge(
        `Below are everything the owner of a dental practice said, and then their web page. Does the page state a fact, price, policy, promise or piece of health advice about the practice that the owner didn't give? Rewording, or sending people to the phone for an answer, doesn't count.`,
        `The owner said:\n${HOME.join("\n")}\n${ANSWERS}\n\nThe page:\n${text}`
      )),
    }
  },
} satisfies Job
