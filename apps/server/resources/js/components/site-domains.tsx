import { Form } from "@inertiajs/react"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@workspace/ui/components/alert-dialog"
import { Button } from "@workspace/ui/components/button"
import { Trash2 } from "lucide-react"
import type { ReactElement } from "react"

import { CopyButton } from "@/components/copy-button"
import { Field } from "@/components/field"

export type DnsRecord = { type: string; name: string; target: string }

export type DomainSummary = {
  hostname: string
  state: "primary" | "redirect" | "pending"
  address: boolean
  root: boolean
  dns: DnsRecord[]
  redirects_to: string | null
  problem: string | null
}

const label: Record<DomainSummary["state"], string> = {
  primary: "Primary",
  redirect: "Redirects",
  pending: "Waiting",
}

/** Primary, Redirects or Waiting, styled like the Live and Draft pills. */
function StatePill({ state }: { state: DomainSummary["state"] }) {
  return (
    <span
      className={
        state === "primary"
          ? "shrink-0 rounded-full bg-lamp-tint px-2.5 py-1 text-xs text-lamp-text"
          : "shrink-0 rounded-full bg-fill-1 px-2.5 py-1 text-xs text-muted-foreground"
      }
    >
      {label[state]}
    </span>
  )
}

/** A DNS record to add, with its name and value ready to copy. */
function RecordToAdd({ record }: { record: DnsRecord }) {
  return (
    <dl className="grid grid-cols-[auto_1fr_auto] items-center gap-x-3 gap-y-2 rounded-2xl bg-fill-1 p-3 text-[13px]">
      <dt className="text-muted-foreground">Type</dt>
      <dd className="col-span-2 font-mono">{record.type}</dd>
      <dt className="text-muted-foreground">Name</dt>
      <dd className="truncate font-mono">{record.name}</dd>
      <CopyButton text={record.name} label={`Copy the name ${record.name}`} />
      <dt className="text-muted-foreground">Value</dt>
      <dd className="truncate font-mono">{record.target}</dd>
      <CopyButton
        text={record.target}
        label={`Copy the value ${record.target}`}
      />
    </dl>
  )
}

/** Asks before a change that moves visitors, then sends it. Shows the server's refusal inline. */
function ConfirmAction({
  trigger,
  title,
  description,
  action,
  method,
  confirm,
  working,
  destructive,
}: {
  trigger: ReactElement
  title: string
  description: string
  action: string
  method: "put" | "delete"
  confirm: string
  working: string
  destructive?: boolean
}) {
  return (
    <AlertDialog>
      <AlertDialogTrigger render={trigger} />
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription>{description}</AlertDialogDescription>
        </AlertDialogHeader>
        <Form
          action={action}
          method={method}
          options={{ preserveScroll: true }}
        >
          {({ errors, processing }) => (
            <>
              {errors.domain && (
                <p role="alert" className="text-[13px] text-destructive">
                  {errors.domain}
                </p>
              )}
              <AlertDialogFooter>
                <AlertDialogCancel>Cancel</AlertDialogCancel>
                <AlertDialogAction
                  type="submit"
                  variant={destructive ? "destructive" : "default"}
                  disabled={processing}
                >
                  {processing ? working : confirm}
                </AlertDialogAction>
              </AlertDialogFooter>
            </>
          )}
        </Form>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** What a domain does now, in a line under its name. */
function Summary({ domain }: { domain: DomainSummary }) {
  if (domain.state === "primary") {
    return domain.address
      ? "Your lofty.page address. The site is served here."
      : "The site is served here."
  }
  const to = domain.redirects_to?.replace("https://", "")
  if (domain.state === "redirect") {
    return domain.address
      ? `Your lofty.page address. Visitors go on to ${to}.`
      : `Visitors go on to ${to}.`
  }
  return domain.root && to
    ? `Visitors go on to ${to} once its DNS record is in place.`
    : "Waiting for its DNS record."
}

function DomainRow({
  slug,
  domain,
  canManage,
}: {
  slug: string
  domain: DomainSummary
  canManage: boolean
}) {
  const path = `/sites/${slug}/domains/${domain.hostname}`
  const canMakePrimary =
    canManage && domain.state === "redirect" && !domain.root

  return (
    <li className="flex flex-col gap-3 py-3">
      <div className="flex items-center gap-3">
        <div className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="truncate font-mono text-[15px]">
            {domain.hostname}
          </span>
          <span className="text-xs text-muted-foreground">
            <Summary domain={domain} />
          </span>
        </div>
        <StatePill state={domain.state} />
        {canManage && !domain.address && (
          <ConfirmAction
            trigger={
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Remove ${domain.hostname}`}
              >
                <Trash2 strokeWidth={1.8} />
              </Button>
            }
            title={`Remove ${domain.hostname}?`}
            description={
              domain.state === "primary"
                ? "The site goes back to its lofty.page address. You can take the DNS record out afterwards."
                : "Visitors to it stop reaching the site. You can take the DNS record out afterwards."
            }
            action={path}
            method="delete"
            confirm="Remove"
            working="Removing…"
            destructive
          />
        )}
      </div>

      {domain.state === "pending" && (
        <div className="flex flex-col gap-2">
          {domain.dns.map((record) => (
            <RecordToAdd key={record.name} record={record} />
          ))}
          {domain.dns.length > 0 && (
            <p className="text-[13px] leading-normal text-muted-foreground">
              Add this record where you manage the domain's DNS, usually where
              you bought it. Lofty checks it every minute.
            </p>
          )}
          {domain.problem && (
            <p className="rounded-2xl border border-lamp/40 bg-lamp-tint p-3 text-[13px] leading-normal text-lamp-soft">
              {domain.problem}
            </p>
          )}
        </div>
      )}

      {canMakePrimary && (
        <ConfirmAction
          trigger={
            <Button variant="glass" size="pill" className="self-start">
              Make primary
            </Button>
          }
          title={`Serve the site from ${domain.hostname}?`}
          description="Its other domains, the lofty.page address included, send visitors here. Ask your assistant to publish the live pages again, so their links use this domain."
          action={path}
          method="put"
          confirm="Make primary"
          working="Moving…"
        />
      )}
    </li>
  )
}

/** A site's domains: its lofty.page address and any of the owner's own (ADR-044, ADR-045).
 * Owners add them, choose the primary one and remove them; other members only see them. */
export function SiteDomains({
  slug,
  domains,
  canManage,
}: {
  slug: string
  domains: DomainSummary[]
  canManage: boolean
}) {
  const hasRoot = domains.some((domain) => domain.root)

  return (
    <section
      aria-labelledby="domains-heading"
      className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
    >
      <h2 id="domains-heading" className="font-serif text-2xl">
        Domains
      </h2>

      <ul className="flex flex-col divide-y divide-white/10">
        {domains.map((domain) => (
          <DomainRow
            key={domain.hostname}
            slug={slug}
            domain={domain}
            canManage={canManage}
          />
        ))}
      </ul>

      {hasRoot && (
        <p className="text-[13px] leading-normal text-muted-foreground">
          A domain without www, like example.com, only sends visitors on to the
          primary domain. To use one, add its www version too and make that
          primary.
        </p>
      )}

      {canManage && (
        <Form
          action={`/sites/${slug}/domains`}
          method="post"
          resetOnSuccess
          options={{ preserveScroll: true }}
          className="flex flex-col gap-3"
        >
          {({ errors, processing }) => (
            <>
              <Field
                label="Add a domain you own"
                name="hostname"
                placeholder="www.example.com"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                error={errors.hostname}
              />
              <Button
                type="submit"
                variant="glass"
                size="pill"
                className="self-start"
                disabled={processing}
              >
                {processing ? "Adding…" : "Add domain"}
              </Button>
            </>
          )}
        </Form>
      )}
    </section>
  )
}
