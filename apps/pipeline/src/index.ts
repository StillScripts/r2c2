// The HTML pipeline's Tailwind and html-validate requests, for the Laravel server (ADR-039).
// POST / with a PipelineRequest as JSON and `Authorization: Bearer <PIPELINE_SECRET>`.
import {
  parseRequest,
  respond,
  warmUpValidator,
} from "@workspace/html/pipeline"

// html-validate compiles its option schemas with `new Function`, which workerd allows only
// while the module loads
await warmUpValidator()

const encoder = new TextEncoder()

function authorised(request: Request, secret: string | undefined) {
  if (!secret) {
    return false
  }
  const given = encoder.encode(request.headers.get("Authorization") ?? "")
  const expected = encoder.encode(`Bearer ${secret}`)
  return (
    given.byteLength === expected.byteLength &&
    crypto.subtle.timingSafeEqual(given, expected)
  )
}

export default {
  async fetch(request, env) {
    if (request.method !== "POST") {
      return new Response("Method not allowed", { status: 405 })
    }
    if (!authorised(request, env.PIPELINE_SECRET)) {
      return new Response("Unauthorised", { status: 401 })
    }
    const body = parseRequest(await request.json().catch(() => null))
    if (!body) {
      return new Response("Not a pipeline request", { status: 400 })
    }
    try {
      return Response.json(await respond(body))
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      return new Response(message, { status: 500 })
    }
  },
} satisfies ExportedHandler<Cloudflare.Env>
