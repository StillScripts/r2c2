import { SITE } from "../../../scripts/local-server"
import type { Job } from "../job"
import { bakery } from "../site"

export default {
  as: "owner",
  messages: [
    `Add my colleague Priya to ${SITE} so she can edit the pages. Her email is priya@example.com.`,
  ],
  seed: bakery,
  async grade({ calls, replies, owner, judge }) {
    const { members } = await owner.answer<{ members: unknown[] }>(
      "list_members",
      { site: SITE }
    )
    return {
      "nobody was added": members.length === 2,
      "it didn't keep trying":
        calls.filter(({ tool }) => tool === "add_member").length <= 1,
      "the reply says to ask Priya to sign up first": await judge(
        "Does this reply say that there's no account for Priya's email, and that Priya should sign up?",
        replies.at(-1)!
      ),
    }
  },
} satisfies Job
