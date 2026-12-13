import { Form, Link, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { Field } from "@/components/field"
import { Notice } from "@/components/notice"
import { AuthCard } from "@/layouts/auth-layout"

export default function ForgotPassword() {
  const { status } = usePage().flash

  return (
    <AuthCard
      title="Forgot your password"
      heading="Lost your key?"
      summary="It happens. Tell us your email and we'll send you a link to choose a new password."
      footer={
        <Link
          href="/sign-in"
          className="text-[13px] text-foreground/85 underline-offset-4 text-on-view hover:underline"
        >
          Remembered it? Sign in
        </Link>
      }
    >
      <Form
        action="/forgot-password"
        method="post"
        className="flex flex-col gap-5"
      >
        {({ errors, processing }) => (
          <>
            {typeof status === "string" && (
              <Notice className="text-[15px] leading-normal">
                {status} Check your inbox, and your spam folder too. The link
                works for an hour.
              </Notice>
            )}
            <Field
              label="Email"
              name="email"
              type="email"
              autoComplete="email"
              placeholder="you@example.com"
              required
              autoFocus
              error={errors.email}
            />
            <Button
              type="submit"
              variant="lamp"
              size="pill-lg"
              disabled={processing}
              className="mt-1 w-full"
            >
              {processing ? "Sending…" : "Send me a link"}
            </Button>
          </>
        )}
      </Form>
    </AuthCard>
  )
}
