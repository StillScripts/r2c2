import { Form, Head, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"
import { LogOut } from "lucide-react"

import { LoftView } from "@/components/loft-view"
import { Wordmark } from "@/components/wordmark"
import type { SharedProps, View } from "@/types"

function initials(name: string) {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join("")
}

export default function Home({ view }: { view: View }) {
  const { user } = usePage<SharedProps>().props
  if (!user) return null
  const firstName = user.name.split(/\s+/)[0]

  return (
    <>
      <Head title="Home" />
      <LoftView view={view} dim="rgb(8 22 34 / 0.2)" />

      <div className="flex min-h-dvh flex-col px-4 pt-5 pb-6 md:px-6 md:pt-[22px]">
        <header className="flex items-center justify-between gap-3">
          <Wordmark />
          <div className="flex h-11 items-center gap-2 rounded-full pr-1.5 pl-4 glass">
            <span className="hidden max-w-48 truncate font-mono text-xs text-muted-foreground sm:inline">
              {user.email}
            </span>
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
        </header>

        <main className="flex flex-1 flex-col items-center justify-center gap-7 py-10 text-center">
          <h1 className="text-on-view font-serif text-[52px] leading-[0.95] tracking-[-0.01em] md:text-[84px]">
            Hello, {firstName}.
          </h1>
          <div className="flex max-w-md flex-col items-center gap-2 rounded-[26px] px-6 py-5 glass">
            <span className="rounded-full bg-lamp-tint px-3 py-1 text-xs font-semibold tracking-[0.08em] text-lamp-soft uppercase">
              Coming soon
            </span>
            <p className="text-[15px] leading-normal text-balance">
              Your loft is ready. Next, you'll connect Claude or ChatGPT here
              and build your site by asking.
            </p>
          </div>
        </main>
      </div>
    </>
  )
}
