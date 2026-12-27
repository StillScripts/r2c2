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
import { Trash2 } from "lucide-react"

import { CopyButton } from "@/components/copy-button"
import { Field } from "@/components/field"
import { Notice } from "@/components/notice"

/** Something that can work on the user's sites: an assistant that signed in, or a token. */
interface Access {
  id: number
  name: string
  last_used_at: string | null
  created_at: string
}

export type AccessToken = Access
export type Connection = Access

const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" })

interface RemoveButtonProps {
  name: string
  action: string
  verb: "Disconnect" | "Revoke"
  removing: string
  consequence: string
}

function RemoveButton({
  name,
  action,
  verb,
  removing,
  consequence,
}: RemoveButtonProps) {
  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={
          <Button variant="ghost" size="icon" aria-label={`${verb} ${name}`} />
        }
      >
        <Trash2 strokeWidth={1.8} />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>
            {verb} {name}?
          </AlertDialogTitle>
          <AlertDialogDescription>{consequence}</AlertDialogDescription>
        </AlertDialogHeader>
        <Form action={action} method="delete">
          {({ processing }) => (
            <AlertDialogFooter>
              <AlertDialogCancel>Cancel</AlertDialogCancel>
              <AlertDialogAction
                type="submit"
                variant="destructive"
                disabled={processing}
              >
                {processing ? removing : verb}
              </AlertDialogAction>
            </AlertDialogFooter>
          )}
        </Form>
      </AlertDialogContent>
    </AlertDialog>
  )
}

function AccessList({
  items,
  path,
  ...removal
}: { items: Access[]; path: string } & Pick<
  RemoveButtonProps,
  "verb" | "removing" | "consequence"
>) {
  if (items.length === 0) return null

  return (
    <ul className="flex flex-col divide-y divide-white/10">
      {items.map((item) => (
        <li key={item.id} className="flex items-center gap-3 py-3">
          <div className="flex min-w-0 flex-1 flex-col">
            <span className="truncate font-medium">{item.name}</span>
            <span className="text-[13px] text-muted-foreground">
              {item.last_used_at
                ? `Last used ${day.format(new Date(item.last_used_at))}`
                : "Not used yet"}
            </span>
          </div>
          <RemoveButton
            name={item.name}
            action={`${path}/${item.id}`}
            {...removal}
          />
        </li>
      ))}
    </ul>
  )
}

/** How to connect an assistant to the MCP server, and what can already work on the sites. */
export function ConnectAssistant({
  mcpUrl,
  connections,
  accessTokens,
}: {
  mcpUrl: string
  connections: Connection[]
  accessTokens: AccessToken[]
}) {
  const { issued_token } = usePage().flash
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
          In Claude or ChatGPT, add a custom connector or app with this address,
          then sign in when it asks. It can then work on your sites as you.
        </p>
      </div>

      <CopyRow text={mcpUrl} label="Copy the address" />

      <div className="flex flex-col gap-3">
        <p className="text-[15px] leading-normal text-muted-foreground">
          For Claude Code, run this, then type{" "}
          <code className="font-mono text-xs text-foreground">/mcp</code> and
          sign in:
        </p>
        <CopyRow
          text={`claude mcp add --transport http loft ${mcpUrl}`}
          label="Copy the command"
        />
      </div>

      <AccessList
        items={connections}
        path="/connections"
        verb="Disconnect"
        removing="Disconnecting…"
        consequence="It loses access to your sites straight away. To use it again, connect it again."
      />

      <div className="flex flex-col gap-1.5 border-t border-white/10 pt-5">
        <h3 className="font-medium">Access tokens</h3>
        <p className="text-[15px] leading-normal text-muted-foreground">
          For a tool that can't sign in for you. Whoever has the token can work
          on your sites as you.
        </p>
      </div>

      {typeof issued_token === "string" && (
        <Notice className="flex flex-col gap-3">
          <p className="text-[15px] leading-normal">
            Have your tool send this header. Copy it now: you won't see the
            token again.
          </p>
          <CopyRow
            text={`Authorization: Bearer ${issued_token}`}
            label="Copy the header"
          />
        </Notice>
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
                placeholder="Where you'll use it"
                required
                maxLength={100}
                error={errors.name}
              />
            </div>
            <Button
              type="submit"
              variant="glass"
              size="pill-lg"
              disabled={processing}
              className="sm:mt-6.5"
            >
              {processing ? "Making…" : "Make a token"}
            </Button>
          </>
        )}
      </Form>

      <AccessList
        items={accessTokens}
        path="/access-tokens"
        verb="Revoke"
        removing="Revoking…"
        consequence="Any assistant using this token loses access to your sites straight away. You can't undo this."
      />
    </section>
  )
}

function CopyRow({ text, label }: { text: string; label: string }) {
  return (
    <div className="flex items-center gap-3 rounded-2xl bg-fill-1 py-2 pr-2 pl-4">
      <code className="min-w-0 flex-1 font-mono text-xs leading-relaxed break-all select-all">
        {text}
      </code>
      <CopyButton text={text} label={label} />
    </div>
  )
}
