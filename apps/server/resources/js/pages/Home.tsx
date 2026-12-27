import { Form, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"
import { LogOut } from "lucide-react"
import { useEffect } from "react"

import {
  ConnectAssistant,
  type AccessToken,
  type Connection,
} from "@/components/connect-assistant"
import { YourSites, type SiteSummary } from "@/components/your-sites"
import { PageShell } from "@/layouts/page-shell"
import { rememberAccount } from "@/lib/has-account"
import type { SharedProps, View } from "@/types"

function initials(name: string) {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join("")
}

export default function Home({
  view,
  sites,
  connections,
  access_tokens,
  mcp_url,
}: {
  view: View
  sites: SiteSummary[]
  connections: Connection[]
  access_tokens: AccessToken[]
  mcp_url: string
}) {
  const { user } = usePage<SharedProps>().props
  useEffect(rememberAccount, [])
  if (!user) return null

  const account = (
    <div className="flex h-11 items-center gap-2 rounded-full pr-1.5 pl-4 glass">
      <span className="hidden max-w-48 truncate font-mono text-xs text-muted-foreground sm:inline">
        {user.email}
      </span>
      {user.is_admin && (
        <span className="rounded-full bg-lamp px-2.5 py-1 text-[11px] font-semibold tracking-wide text-lamp-ink uppercase">
          Admin
        </span>
      )}
      <span
        aria-label={user.name}
        className="grid size-8.5 place-items-center rounded-full bg-[#e9d7c0] text-[13px] font-bold text-[#2a1d10]"
      >
        {initials(user.name)}
      </span>
      <Form action="/sign-out" method="post">
        <Button
          type="submit"
          variant="ghost"
          size="icon"
          aria-label="Sign out"
          className="size-8.5 rounded-full"
        >
          <LogOut strokeWidth={1.8} />
        </Button>
      </Form>
    </div>
  )

  return (
    <PageShell title="Home" view={view} headerEnd={account}>
      <h1 className="font-serif text-[52px] leading-[0.95] tracking-[-0.01em] text-on-view md:text-[84px]">
        Hello, {user.name.split(/\s+/)[0]}.
      </h1>
      <YourSites sites={sites} />
      <ConnectAssistant
        mcpUrl={mcp_url}
        connections={connections}
        accessTokens={access_tokens}
      />
    </PageShell>
  )
}
