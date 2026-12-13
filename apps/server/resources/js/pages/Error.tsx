import { Head, Link } from "@inertiajs/react"
import { buttonVariants } from "@workspace/ui/components/button"

import { LoftView } from "@/components/loft-view"

interface Props {
  error: {
    status: number
    message: string
  }
}

export default function Error({ error }: Props) {
  return (
    <>
      <Head title={error.message} />
      <LoftView dim="rgb(6 9 20 / 0.5)" />
      <main className="flex min-h-dvh flex-col items-center justify-center gap-6 px-6 text-center">
        <div className="flex flex-col items-center gap-3 text-on-view">
          <p className="font-mono text-sm text-lamp-text">{error.status}</p>
          <h1 className="font-serif text-5xl leading-none md:text-[64px]">
            {error.message}
          </h1>
        </div>
        <Link
          href="/home"
          className={buttonVariants({ variant: "glass", size: "pill" })}
        >
          Back to your loft
        </Link>
      </main>
    </>
  )
}
