// Run as `vpx packages/html/src/pipeline-cli.ts`: reads one JSON request on stdin and writes
// the JSON response on stdout. A failure exits nonzero with the error on stderr.
import { text } from "node:stream/consumers"
import { type PipelineRequest, respond } from "./pipeline"

const request = JSON.parse(await text(process.stdin)) as PipelineRequest
process.stdout.write(JSON.stringify(await respond(request)))
