import { Form, Link, router } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"
import { useEffect, type ReactNode } from "react"

import { PageShell } from "@/layouts/page-shell"
import { hasAccount, rememberAccount } from "@/lib/has-account"

interface AuthLayoutProps {
  title: string
  heading: string
  summary: string
  current: "sign-in" | "sign-up"
  submit: string
  submitting: string
  children: (errors: Partial<Record<string, string>>) => ReactNode
}

const tabs = [
  { id: "sign-in", label: "Sign in", href: "/sign-in" },
  { id: "sign-up", label: "Create account", href: "/sign-up" },
] as const

/** The front door: a glass card over the Harbour view, switching between signing in and signing up. */
interface AuthCardProps {
  title: string
  heading: ReactNode
  summary: ReactNode
  children: ReactNode
  footer?: ReactNode
}

/** The front door's frame: a big heading over the Harbour view, then a glass card. */
export function AuthCard({
  title,
  heading,
  summary,
  children,
  footer,
}: AuthCardProps) {
  return (
    <PageShell title={title} home="/">
      <div className="flex max-w-xl flex-col items-center gap-3 text-on-view">
        <h1 className="font-serif text-[44px] leading-[0.95] tracking-[-0.01em] md:text-[64px]">
          {heading}
        </h1>
        <p className="text-base leading-[1.45] text-balance text-foreground/90 md:text-lg">
          {summary}
        </p>
      </div>

      <div className="w-full max-w-[420px] rounded-[26px] p-5 text-left glass md:p-6">
        {children}
      </div>

      {footer}
    </PageShell>
  )
}

export function AuthLayout({
  title,
  heading,
  summary,
  current,
  submit,
  submitting,
  children,
}: AuthLayoutProps) {
  // Guests are sent to sign in; a device that has never signed in starts on sign-up instead.
  useEffect(() => {
    if (current === "sign-in" && !hasAccount()) {
      router.visit("/sign-up", { replace: true })
    }
  }, [current])

  return (
    <AuthCard
      title={title}
      heading={heading}
      summary={summary}
      footer={
        <p className="max-w-sm text-[13px] leading-normal text-balance text-foreground/85 text-on-view">
          Your loft keeps your sites, pages and enquiries. Build them by asking
          Claude or ChatGPT.
        </p>
      }
    >
      <nav
        aria-label="Account"
        className="mb-6 grid grid-cols-2 gap-1 rounded-full bg-fill-1 p-1"
      >
        {tabs.map((tab) => (
          <Link
            key={tab.id}
            href={tab.href}
            onClick={tab.id === "sign-in" ? rememberAccount : undefined}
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
      <AuthForm
        action={`/${current}`}
        resetOnError={["password"]}
        submit={submit}
        submitting={submitting}
      >
        {children}
      </AuthForm>
    </AuthCard>
  )
}

interface AuthFormProps {
  action: string
  submit: string
  submitting: string
  resetOnError?: string[]
  children: (errors: Partial<Record<string, string>>) => ReactNode
}

/** A front-door form: its fields, then one lamp button that names what it does. */
export function AuthForm({
  action,
  submit,
  submitting,
  resetOnError,
  children,
}: AuthFormProps) {
  return (
    <Form
      action={action}
      method="post"
      resetOnError={resetOnError}
      className="flex flex-col gap-5"
    >
      {({ errors, processing }) => (
        <>
          {children(errors)}
          <Button
            type="submit"
            variant="lamp"
            size="pill-lg"
            disabled={processing}
            className="mt-1 w-full"
          >
            {processing ? submitting : submit}
          </Button>
        </>
      )}
    </Form>
  )
}
