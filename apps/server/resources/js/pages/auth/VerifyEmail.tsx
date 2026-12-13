import { Form, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { Notice } from "@/components/notice"
import { AuthCard } from "@/layouts/auth-layout"

export default function VerifyEmail({ email }: { email: string }) {
  const { status } = usePage().flash

  return (
    <AuthCard
      title="Check your inbox"
      heading="Check your inbox."
      summary={
        <>
          We sent a link to <strong className="font-medium">{email}</strong>.
          Open it to move into your loft.
        </>
      }
    >
      <div className="flex flex-col gap-4">
        {typeof status === "string" && (
          <Notice className="text-[15px] leading-normal">{status}</Notice>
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
    </AuthCard>
  )
}
