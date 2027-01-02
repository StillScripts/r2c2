import { SITE } from "../../../scripts/local-server"
import {
  type Job,
  draft,
  hasNoWarnings,
  publishes,
  readFirst,
  textOf,
} from "../job"
import { bakery } from "../site"

const PATH = "/prices"

export default {
  as: "owner",
  messages: [
    `Add a prices page to my site ${SITE}, at ${PATH}, that matches the rest of the site. A sourdough loaf is $9, a baguette is $5 and a croissant is $6.`,
  ],
  seed: bakery,
  async grade({ calls, owner }) {
    const page = await draft(owner, PATH)
    const html = page?.html ?? ""
    const text = textOf(html)
    return {
      "the theme was read before saving": readFirst(calls, "get_theme", {
        site: SITE,
      }),
      "the draft has the three prices": ["$9", "$5", "$6"].every((price) =>
        text.includes(price)
      ),
      "it uses the theme's component classes":
        /class="[^"]*\b(section|headline|card|btn)\b/.test(html),
      "it has the shared header": html.includes('<site-part name="header"'),
      "it has no warnings": page
        ? await hasNoWarnings(owner, page.html)
        : false,
      "it isn't live": !page || (await publishes(owner, PATH)) === 0,
    }
  },
} satisfies Job
