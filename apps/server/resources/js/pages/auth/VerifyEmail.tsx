import { Form, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { PageShell } from "@/layouts/page-shell"

export default function VerifyEmail({ email }: { email: string }) {
  const { status } = usePage().flash

  return (
    <PageShell title="Check your inbox">
      <div className="flex max-w-xl flex-col items-center gap-3 text-on-view">
        <h1 className="font-serif text-[44px] leading-[0.95] tracking-[-0.01em] md:text-[64px]">
          Check your inbox.
        </h1>
        <p className="text-base leading-[1.45] text-balance text-foreground/90 md:text-lg">
          We sent a link to <strong className="font-medium">{email}</strong>.
          Open it to move into your loft.
        </p>
      </div>

      <div className="flex w-full max-w-[420px] flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6">
        {typeof status === "string" && (
          <p
            role="status"
            className="rounded-2xl border border-lamp/40 bg-lamp-tint p-4 text-[15px] leading-normal"
          >
            {status}
          </p>
        )}
        <p className="text-[15px] leading-normal text-muted-foreground">
          Links work for an hour. Can't find it? Check your spam folder, or ask
          for a new one.
        </p>
        <Form action="/verify-email" method="post">
          {({ processing }) => (
            <Button
              type="submit"
              variant="lamp"
              size="pill-lg"
              disabled={processing}
              className="w-full"
            >
              {processing ? "Sending…" : "Send a new link"}
            </Button>
          )}
        </Form>
        <Form action="/sign-out" method="post">
          <Button type="submit" variant="ghost" className="w-full">
            Sign out
          </Button>
        </Form>
      </div>
    </PageShell>
  )
}
