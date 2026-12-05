import { Field } from "@/components/field"
import { AuthLayout } from "@/layouts/auth-layout"

export default function SignUp() {
  return (
    <AuthLayout
      title="Create your account"
      heading="Make yourself at home."
      summary="Create your loft, then build your site by asking the assistant you already use."
      current="sign-up"
      submit="Create account"
      submitting="Creating your loft…"
    >
      {(errors) => (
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
        </>
      )}
    </AuthLayout>
  )
}
