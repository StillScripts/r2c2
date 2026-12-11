import { execFileSync } from "node:child_process"
import { existsSync } from "node:fs"
import { homedir } from "node:os"
import { join } from "node:path"
import { parseEnv } from "node:util"

// Sets the production edge's secrets from the server's, so nobody copies one by hand
// (docs/deploy.md step 5). Reads two keys from the VM's .env over SSH as r2c2, with the
// deploy key when you have it, and passes values through stdin; none is printed.
// Usage: vp run --filter edge secrets:sync <host>, or with DEPLOY_HOST set.

const ENV_FILE = "/srv/r2c2/shared/.env"
const DEPLOY_KEY = join(homedir(), ".ssh", "r2c2-deploy")

const fail = (message: string): never => {
  console.error(message)
  process.exit(1)
}

const host =
  process.argv[2] ??
  process.env.DEPLOY_HOST ??
  fail("Give the VM's address: secrets:sync <host>, or set DEPLOY_HOST.")

const run = (command: string, args: string[], input?: string) =>
  execFileSync(command, args, {
    cwd: new URL("..", import.meta.url),
    input,
    encoding: "utf8",
    stdio: [input === undefined ? "ignore" : "pipe", "pipe", "inherit"],
  }).trim()

// Only the two lines leave the VM; parseEnv reads them as dotenv would
const serverEnv = parseEnv(
  run("ssh", [
    ...(existsSync(DEPLOY_KEY) ? ["-i", DEPLOY_KEY] : []),
    `r2c2@${host}`,
    `grep -E '^(export +)?(R2C2_SIGNING_SECRET|TURNSTILE_SITE_KEY) *=' ${ENV_FILE} || true`,
  ])
)

const env = (name: string) =>
  serverEnv[name] || fail(`${name} isn't set in ${ENV_FILE} on ${host}.`)

const turnstileSecret = (sitekey: string) => {
  const widget = JSON.parse(
    run("vp", [
      "exec",
      "wrangler",
      "turnstile",
      "widget",
      "get",
      sitekey,
      "--json",
    ])
  ) as { secret?: string; result?: { secret?: string } }
  return (
    (widget.result ?? widget).secret ??
    fail(`The Turnstile widget ${sitekey} returned no secret.`)
  )
}

const secrets = {
  R2C2_SIGNING_SECRET: env("R2C2_SIGNING_SECRET"),
  TURNSTILE_SECRET: turnstileSecret(env("TURNSTILE_SITE_KEY")),
}

run(
  "vp",
  ["exec", "wrangler", "secret", "bulk", "--env", "production"],
  JSON.stringify(secrets)
)
console.log(`Set ${Object.keys(secrets).join(", ")} on the edge`)
