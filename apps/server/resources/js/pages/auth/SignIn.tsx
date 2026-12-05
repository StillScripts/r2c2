import { Form } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { Field } from "@/components/field"
import { AuthLayout } from "@/layouts/auth-layout"

export default function SignIn() {
  return (
    <AuthLayout
      title="Sign in"
      heading="Welcome back."
      summary="Sign in to pick up where you left off."
      current="sign-in"
    >
      <Form
        action="/sign-in"
        method="post"
        resetOnError={["password"]}
        className="flex flex-col gap-5"
      >
        {({ errors, processing }) => (
          <>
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
            <Field
              label="Password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              error={errors.password}
            />
            <label className="flex items-center gap-3 text-sm text-muted-foreground">
              <input
                type="checkbox"
                name="remember"
                value="true"
                defaultChecked
                className="size-4.5 rounded accent-lamp"
              />
              Keep me signed in on this device
            </label>
            <Button
              type="submit"
              variant="lamp"
              disabled={processing}
              className="mt-1 h-12 w-full rounded-full text-base"
            >
              {processing ? "Signing in…" : "Sign in"}
            </Button>
          </>
        )}
      </Form>
    </AuthLayout>
  )
}
