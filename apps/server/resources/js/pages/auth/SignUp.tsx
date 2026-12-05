import { Form } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { Field } from "@/components/field"
import { AuthLayout } from "@/layouts/auth-layout"

export default function SignUp() {
  return (
    <AuthLayout
      title="Create your account"
      heading="Make yourself at home."
      summary="Create your loft, then build your site by asking the assistant you already use."
      current="sign-up"
    >
      <Form
        action="/sign-up"
        method="post"
        resetOnError={["password"]}
        className="flex flex-col gap-5"
      >
        {({ errors, processing }) => (
          <>
            <Field
              label="Your name"
              name="name"
              autoComplete="name"
              placeholder="Alex Morgan"
              required
              autoFocus
              error={errors.name}
            />
            <Field
              label="Email"
              name="email"
              type="email"
              autoComplete="email"
              placeholder="you@example.com"
              required
              error={errors.email}
            />
            <Field
              label="Password"
              name="password"
              type="password"
              autoComplete="new-password"
              minLength={8}
              required
              hint="At least 8 characters."
              error={errors.password}
            />
            <Button
              type="submit"
              variant="lamp"
              disabled={processing}
              className="mt-1 h-12 w-full rounded-full text-base"
            >
              {processing ? "Creating your loft…" : "Create account"}
            </Button>
          </>
        )}
      </Form>
    </AuthLayout>
  )
}
