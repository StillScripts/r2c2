import { Form, usePage } from "@inertiajs/react"
import { Button } from "@workspace/ui/components/button"

import { AuthCard } from "@/layouts/auth-layout"
import type { SharedProps } from "@/types"

interface AuthorizeProps {
  assistant: string
  /** The host the browser goes to next. */
  destination: string
  /** Whether that's an app on this computer, which could be any app. */
  local: boolean
}

export default function Authorize({
  assistant,
  destination,
  local,
}: AuthorizeProps) {
  // The address carries the assistant's request, which the answer posts back to.
  const { url, props } = usePage<SharedProps>()

  return (
    <AuthCard
      title={`Connect ${assistant}`}
      heading={`Let ${assistant} in?`}
      summary="It will work on your sites as you."
    >
      <div className="flex flex-col gap-5 text-[15px] leading-normal">
        <p>
          {assistant} will be able to see, edit, publish and take down pages on
          every site you belong to. On sites you own, it can also change
          settings and members.
        </p>
        <p className="text-muted-foreground">
          You can disconnect it from your loft whenever you like.
        </p>

        <dl className="flex flex-col gap-3 border-y border-white/10 py-4 text-[13px]">
          <Detail label="Your account">{props.user?.email}</Detail>
          <Detail label="Takes you to">
            {local ? `${destination} (this computer)` : destination}
          </Detail>
        </dl>

        {local && (
          <p className="rounded-2xl border border-lamp/40 bg-lamp-tint p-4">
            Only allow this if you just started connecting {assistant} on this
            computer. Another program could be asking in its name.
          </p>
        )}

        <Form action={url} method="post" className="flex flex-col gap-2">
          {({ processing }) => (
            <>
              <Button
                type="submit"
                name="allow"
                value="true"
                variant="lamp"
                size="pill-lg"
                disabled={processing}
              >
                Allow
              </Button>
              <Button
                type="submit"
                name="allow"
                value="false"
                variant="ghost"
                size="pill-lg"
                disabled={processing}
              >
                Cancel
              </Button>
            </>
          )}
        </Form>
      </div>
    </AuthCard>
  )
}

function Detail({ label, children }: { label: string; children?: string }) {
  return (
    <div className="flex items-baseline justify-between gap-4">
      <dt className="shrink-0 text-muted-foreground">{label}</dt>
      <dd className="min-w-0 truncate font-mono text-xs">{children}</dd>
    </div>
  )
}
