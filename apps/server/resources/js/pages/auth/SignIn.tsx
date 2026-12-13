import { Link } from "@inertiajs/react"

import { Field } from "@/components/field"
import { AuthLayout } from "@/layouts/auth-layout"

export default function SignIn() {
  return (
    <AuthLayout
      title="Sign in"
      heading="Welcome back."
      summary="Sign in to pick up where you left off."
      current="sign-in"
      submit="Sign in"
      submitting="Signing in…"
    >
      {(errors) => (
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
          <Link
            href="/forgot-password"
            className="-mt-2 self-end text-[13px] text-muted-foreground underline-offset-4 hover:text-foreground hover:underline"
          >
            Forgot your password?
          </Link>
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
        </>
      )}
    </AuthLayout>
  )
}
