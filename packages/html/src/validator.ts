import { HtmlValidate } from "html-validate"
import type { Issue } from "./issues"

const validator = new HtmlValidate({
  root: true,
  elements: [
    "html5",
    {
      "site-form": { flow: true, transparent: true },
    },
  ],
  rules: {
    "heading-level": ["error", { allowMultipleH1: false }],
    "empty-heading": "error",
    "input-missing-label": "error",
    "wcag/h30": "error",
  },
})

export async function validateStructure(html: string): Promise<Issue[]> {
  const report = await validator.validateString(html)
  return report.results.flatMap((result) =>
    result.messages.map(({ line, column, ruleId, message }) => ({
      line,
      column,
      rule: ruleId,
      message: `${message}.`,
    }))
  )
}

/**
 * Runs the validator once, so html-validate compiles the schemas for its config. A Worker
 * calls this while its module loads: workerd forbids that code generation during a request.
 */
export const warmUpValidator = () =>
  validateStructure(
    '<!doctype html><html lang="en"><head><title>x</title></head><body><h1>x</h1></body></html>'
  )
