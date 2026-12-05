import { Input } from "@workspace/ui/components/input"
import { Eye, EyeOff } from "lucide-react"
import { useId, useState, type ComponentProps } from "react"

interface FieldProps extends ComponentProps<"input"> {
  label: string
  error?: string
  hint?: string
}

/** A labelled input on glass, with its validation message under it. */
export function Field({ label, error, hint, type, ...props }: FieldProps) {
  const id = useId()
  const [revealed, setRevealed] = useState(false)
  const password = type === "password"
  const note = error ?? hint

  return (
    <div className="flex flex-col gap-2">
      <label
        htmlFor={id}
        className="text-[13px] font-medium text-muted-foreground"
      >
        {label}
      </label>
      <div className="relative">
        <Input
          id={id}
          type={password && revealed ? "text" : type}
          aria-invalid={error ? true : undefined}
          aria-describedby={note ? `${id}-note` : undefined}
          className="h-12 rounded-2xl border-white/14 bg-fill-1 px-4 text-[15px] placeholder:text-placeholder autofill:shadow-[inset_0_0_0_100px_#1b2032] autofill:[-webkit-text-fill-color:var(--foreground)] hover:border-white/25 md:text-[15px]"
          {...props}
        />
        {password && (
          <button
            type="button"
            onClick={() => setRevealed(!revealed)}
            aria-label={revealed ? "Hide password" : "Show password"}
            aria-pressed={revealed}
            className="absolute inset-y-0 right-1 grid w-11 place-items-center rounded-full text-muted-foreground outline-none hover:text-foreground focus-visible:text-lamp-text"
          >
            {revealed ? (
              <EyeOff className="size-4.5" strokeWidth={1.8} />
            ) : (
              <Eye className="size-4.5" strokeWidth={1.8} />
            )}
          </button>
        )}
      </div>
      {note && (
        <p
          id={`${id}-note`}
          className={
            error
              ? "text-[13px] text-removed-text"
              : "text-[13px] text-muted-foreground"
          }
        >
          {note}
        </p>
      )}
    </div>
  )
}
