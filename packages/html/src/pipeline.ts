// The requests the Laravel Rust app sends to this package (ADR-027): the parts of the pipeline
// that need Tailwind's compiler or html-validate. `pipeline-cli.ts` reads one from stdin.
import { loadTheme, themeProblem } from "./theme"
import { validateStructure } from "./validator"

export type PipelineRequest =
  | { request: "invalidClasses"; theme: string; classes: string[] }
  | { request: "compileCss"; theme: string; classes: string[] }
  | { request: "validateStructure"; html: string }
  | { request: "themeProblem"; theme: string }

export async function respond(request: PipelineRequest): Promise<unknown> {
  switch (request.request) {
    case "invalidClasses":
      return (await loadTheme(request.theme)).invalidClasses(request.classes)
    case "compileCss":
      return (await loadTheme(request.theme)).build(request.classes)
    case "validateStructure":
      return validateStructure(request.html)
    case "themeProblem":
      return (await themeProblem(request.theme)) ?? null
  }
}
