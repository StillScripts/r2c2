import { Form, Link } from "@inertiajs/react"
import { Button, buttonVariants } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"

import { Field } from "@/components/field"
import { AuthCard } from "@/layouts/auth-layout"

interface ResetPasswordProps {
  token: string
  email: string
  expired: boolean
}

export default function ResetPassword({
  token,
  email,
  expired,
}: ResetPasswordProps) {
  if (expired) {
    return (
      <AuthCard
        title="Link expired"
        heading="That key's gone stale."
        summary="Reset links work for an hour, and only once. Ask for a fresh one and you'll be back in no time."
      >
        <Link
          href="/forgot-password"
          className={cn(
            buttonVariants({ variant: "lamp", size: "pill-lg" }),
            "w-full"
          )}
        >
          Send me a new link
        </Link>
      </AuthCard>
    )
  }

  return (
    <AuthCard
      title="Choose a new password"
      heading="A fresh start."
      summary="Choose a new password, and you'll go straight back into your loft."
    >
      <Form
        action="/reset-password"
        method="post"
        resetOnError={["password"]}
        className="flex flex-col gap-5"
      >
        {({ errors, processing }) => (
          <>
            <input type="hidden" name="token" value={token} />
            <Field
              label="Email"
              name="email"
              type="email"
              autoComplete="username"
              defaultValue={email}
              readOnly
              error={errors.email}
            />
            <Field
              label="New password"
              name="password"
              type="password"
              autoComplete="new-password"
              minLength={8}
              required
              autoFocus
              hint="At least 8 characters."
              error={errors.password}
            />
            <Button
              type="submit"
              variant="lamp"
              size="pill-lg"
              disabled={processing}
              className="mt-1 w-full"
            >
              {processing ? "Saving…" : "Save and step inside"}
            </Button>
          </>
        )}
      </Form>
    </AuthCard>
  )
}
