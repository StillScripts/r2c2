import { Button } from "@workspace/ui/components/button"
import { Check, Copy } from "lucide-react"
import { useState } from "react"

/** Copies `text`; `label` names what it copies when several sit side by side. */
export function CopyButton({ text, label }: { text: string; label?: string }) {
  const [copied, setCopied] = useState(false)

  return (
    <Button
      type="button"
      variant="glass"
      size="pill"
      aria-label={label}
      onClick={async () => {
        await navigator.clipboard.writeText(text)
        setCopied(true)
      }}
    >
      {copied ? <Check strokeWidth={1.8} /> : <Copy strokeWidth={1.8} />}
      {copied ? "Copied" : "Copy"}
    </Button>
  )
}
