import { Head, Link } from "@inertiajs/react"
import { cn } from "@workspace/ui/lib/utils"
import type { ReactNode } from "react"

import { LoftView } from "@/components/loft-view"
import { Wordmark } from "@/components/wordmark"

interface AuthLayoutProps {
  title: string
  heading: string
  summary: string
  current: "sign-in" | "sign-up"
  children: ReactNode
}

const tabs = [
  { id: "sign-in", label: "Sign in", href: "/sign-in" },
  { id: "sign-up", label: "Create account", href: "/sign-up" },
] as const

/** The front door: a glass card over the Harbour view, switching between signing in and signing up. */
export function AuthLayout({
  title,
  heading,
  summary,
  current,
  children,
}: AuthLayoutProps) {
  return (
    <>
      <Head title={title} />
      <LoftView dim="rgb(8 22 34 / 0.2)" />

      <div className="flex min-h-dvh flex-col px-4 pt-5 pb-6 md:px-6 md:pt-[22px]">
        <header>
          <Wordmark />
        </header>

        <main className="flex flex-1 flex-col items-center justify-center gap-7 py-10">
          <div className="text-on-view flex max-w-xl flex-col items-center gap-3 text-center">
            <h1 className="font-serif text-[44px] leading-[0.95] tracking-[-0.01em] md:text-[64px]">
              {heading}
            </h1>
            <p className="text-base leading-[1.45] text-balance text-foreground/90 md:text-lg">
              {summary}
            </p>
          </div>

          <div className="w-full max-w-[420px] rounded-[26px] p-5 glass md:p-6">
            <nav
              aria-label="Account"
              className="mb-6 grid grid-cols-2 gap-1 rounded-full bg-fill-1 p-1"
            >
              {tabs.map((tab) => (
                <Link
                  key={tab.id}
                  href={tab.href}
                  aria-current={tab.id === current ? "page" : undefined}
                  className={cn(
                    "grid h-10 place-items-center rounded-full text-sm font-medium transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
                    tab.id === current
                      ? "bg-fill-selected text-foreground"
                      : "text-muted-foreground hover:text-foreground"
                  )}
                >
                  {tab.label}
                </Link>
              ))}
            </nav>
            {children}
          </div>

          <p className="text-on-view max-w-sm text-center text-[13px] leading-normal text-balance text-foreground/85">
            Your loft keeps your sites, pages and enquiries. Build them by
            asking Claude or ChatGPT.
          </p>
        </main>
      </div>
    </>
  )
}
