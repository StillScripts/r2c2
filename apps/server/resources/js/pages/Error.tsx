import { Head, Link } from "@inertiajs/react"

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
        <div className="text-on-view flex flex-col items-center gap-3">
          <p className="font-mono text-sm text-lamp-text">{error.status}</p>
          <h1 className="font-serif text-5xl leading-none md:text-[64px]">
            {error.message}
          </h1>
        </div>
        <Link
          href="/"
          className="inline-flex h-11 items-center rounded-full px-5 text-sm font-medium glass outline-none hover:border-white/30 focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          Back to your loft
        </Link>
      </main>
    </>
  )
}
