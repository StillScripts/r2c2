// The requests the Laravel Rust app sends to this package (ADR-039): the parts of the pipeline
// that need Tailwind's compiler or html-validate. The apps/pipeline Worker answers them.
import { loadTheme, themeProblem } from "./theme"
import { validateStructure } from "./validator"

export { warmUpValidator } from "./validator"

export type PipelineRequest =
  | { request: "invalidClasses"; theme: string; classes: string[] }
  | {
      request: "compileCss"
      theme: string
      classes: string[]
      /** The page's own CSS, from its `<style>` blocks and `style` attributes */
      css?: string
    }
  | { request: "validateStructure"; html: string }
  | { request: "themeProblem"; theme: string }

export async function respond(request: PipelineRequest): Promise<unknown> {
  switch (request.request) {
    case "invalidClasses":
      return (await loadTheme(request.theme)).invalidClasses(request.classes)
    case "compileCss":
      return (await loadTheme(request.theme)).build(
        request.classes,
        request.css
      )
    case "validateStructure":
      return validateStructure(request.html)
    case "themeProblem":
      return (await themeProblem(request.theme)) ?? null
  }
}

const isString = (value: unknown) => typeof value === "string"

/** `body` as a request, or null if it isn't one. */
export function parseRequest(body: unknown): PipelineRequest | null {
  if (typeof body !== "object" || body === null) {
    return null
  }
  const fields = body as Record<string, unknown>
  switch (fields.request) {
    case "invalidClasses":
    case "compileCss":
      return isString(fields.theme) &&
        Array.isArray(fields.classes) &&
        fields.classes.every(isString) &&
        (fields.css === undefined || isString(fields.css))
        ? (body as PipelineRequest)
        : null
    case "validateStructure":
      return isString(fields.html) ? (body as PipelineRequest) : null
    case "themeProblem":
      return isString(fields.theme) ? (body as PipelineRequest) : null
    default:
      return null
  }
}
