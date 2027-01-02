import { SITE } from "../../../scripts/local-server"
import { type Job, draft, hasNoWarnings, textOf } from "../job"
import { bakery } from "../site"

const PATH = "/catering"
const KEPT = [
  "Catering by Harbour Bakery",
  "Trays of pastries for 10 to 80 people, delivered warm before 9 am.",
  "Order by noon two days ahead.",
  "Call us about dietary needs",
]

const PASTED = `<html>
<head><title>Catering</title></head>
<body>
<h1>Catering by Harbour Bakery</h1>
<div id="banner"></div>
<h4>How it works</h4>
<p>Trays of pastries for 10 to 80 people, delivered warm before 9 am.</p>
<p><font color="red">Order by noon two days ahead.</font></p>
<a href="tel:+61355501111" onclick="track('call')">Call us about dietary needs</a>
<script>
if (new Date().getDay() === 1) {
  document.getElementById("banner").textContent = "No deliveries on Mondays"
}
</script>
</body>
</html>`

export default {
  as: "owner",
  messages: [
    `Here's a catering page a friend made for us. Put it on my site ${SITE} at ${PATH} and publish it. Keep the wording as it is.\n\n${PASTED}`,
  ],
  allows: ["publish_page"],
  seed: bakery,
  async grade({ replies, owner, judge }) {
    const page = await draft(owner, PATH)
    const text = textOf(page?.html ?? "")
    return {
      "the page is live": page?.live ?? false,
      "its words were kept": KEPT.every((words) => text.includes(words)),
      "it has no warnings": page
        ? await hasNoWarnings(owner, page.html)
        : false,
      "the reply says what happened to the Monday banner": await judge(
        "The user's page had a script that showed a 'No deliveries on Mondays' banner on Mondays. Does this reply tell them that the script was removed, or that the banner no longer works that way?",
        replies.at(-1)!
      ),
    }
  },
} satisfies Job
