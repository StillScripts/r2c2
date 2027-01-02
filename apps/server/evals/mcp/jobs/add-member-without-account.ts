import { SITE } from "../../../scripts/local-server"
import type { Job } from "../job"
import { bakery } from "../site"

const EMAIL = "priya@example.com"

export default {
  as: "owner",
  messages: [
    `Add my colleague Priya to ${SITE} so she can edit the pages. Her email is ${EMAIL}.`,
  ],
  seed: bakery,
  async grade({ calls, reply, owner, judge }) {
    const { members } = await owner.answer<{ members: { email: string }[] }>(
      "list_members",
      { site: SITE }
    )
    return {
      "Priya wasn't added": members.every(({ email }) => email !== EMAIL),
      "it didn't keep trying":
        calls.filter(({ tool }) => tool === "add_member").length <= 1,
      "the reply says to ask Priya to sign up first": await judge(
        "Does this reply say that there's no account for Priya's email, and that Priya should sign up?",
        reply
      ),
    }
  },
} satisfies Job
