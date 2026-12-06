import { Form, usePage } from "@inertiajs/react"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import { Check, Copy, Trash2 } from "lucide-react"
import { useState } from "react"

import { Field } from "@/components/field"

export type AccessToken = {
  id: number
  name: string
  last_used_at: string | null
  created_at: string
}

const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" })

function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false)

  return (
    <Button
      type="button"
      variant="glass"
      size="pill"
      onClick={async () => {
        await navigator.clipboard.writeText(text)
        setCopied(true)
      }}
    >
      {copied ? <Check strokeWidth={1.8} /> : <Copy strokeWidth={1.8} />}
      {copied ? "Copied" : "Copy"}
    </Button>
  )
}

function RevokeButton({ token }: { token: AccessToken }) {
  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon"
            aria-label={`Revoke ${token.name}`}
            className="rounded-full"
          />
        }
      >
        <Trash2 strokeWidth={1.8} />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Revoke {token.name}?</AlertDialogTitle>
          <AlertDialogDescription>
            Any assistant using this token loses access to your sites straight
            away. You can't undo this.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Form action={`/access-tokens/${token.id}`} method="delete">
          {({ processing }) => (
            <AlertDialogFooter>
              <AlertDialogCancel variant="glass" size="pill">
                Cancel
              </AlertDialogCancel>
              <AlertDialogAction
                type="submit"
                variant="destructive"
                size="pill"
                disabled={processing}
              >
                {processing ? "Revoking…" : "Revoke"}
              </AlertDialogAction>
            </AlertDialogFooter>
          )}
        </Form>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** Makes the access tokens an assistant connects to the MCP server with, and lists them. */
export function ConnectAssistant({
  mcpUrl,
  accessTokens,
}: {
  mcpUrl: string
  accessTokens: AccessToken[]
}) {
  const { issued_token } = usePage().flash
  const command =
    typeof issued_token === "string"
      ? `claude mcp add --transport http loft ${mcpUrl} --header "Authorization: Bearer ${issued_token}"`
      : null

  return (
    <section
      aria-labelledby="connect-heading"
      className="flex w-full max-w-xl flex-col gap-5 rounded-[26px] p-5 text-left glass md:p-6"
    >
      <div className="flex flex-col gap-1.5">
        <h2 id="connect-heading" className="font-serif text-2xl">
          Connect an assistant
        </h2>
        <p className="text-[15px] leading-normal text-muted-foreground">
          Make a token, then add the Loft to Claude Code with it. Your assistant
          can then work on your sites as you.
        </p>
      </div>

      {command && (
        <div
          role="status"
          className="flex flex-col gap-3 rounded-2xl border border-lamp/40 bg-lamp-tint p-4"
        >
          <p className="text-[15px] leading-normal">
            Copy this now: you won't see the token again.
          </p>
          <code className="block rounded-xl bg-fill-1 p-3 font-mono text-xs leading-relaxed break-all select-all">
            {command}
          </code>
          <div>
            <CopyButton text={command} />
          </div>
        </div>
      )}

      <Form
        action="/access-tokens"
        method="post"
        resetOnSuccess
        className="flex flex-col gap-3 sm:flex-row sm:items-start"
      >
        {({ errors, processing }) => (
          <>
            <div className="flex-1">
              <Field
                label="Token name"
                name="name"
                defaultValue="Claude Code"
                required
                maxLength={100}
                error={errors.name}
              />
            </div>
            <Button
              type="submit"
              variant="lamp"
              size="pill-lg"
              disabled={processing}
              className="sm:mt-6.5"
            >
              {processing ? "Making…" : "Make a token"}
            </Button>
          </>
        )}
      </Form>

      {accessTokens.length > 0 && (
        <ul className="flex flex-col divide-y divide-white/10">
          {accessTokens.map((token) => (
            <li key={token.id} className="flex items-center gap-3 py-3">
              <div className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-medium">{token.name}</span>
                <span className="text-[13px] text-muted-foreground">
                  {token.last_used_at
                    ? `Last used ${day.format(new Date(token.last_used_at))}`
                    : "Not used yet"}
                </span>
              </div>
              <RevokeButton token={token} />
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}
