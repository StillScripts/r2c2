import alps from "../../images/views/alps.svg"
import coast from "../../images/views/coast.svg"
import harbour from "../../images/views/harbour.svg"
import plant from "../../images/views/window-plant.svg"
import type { View } from "@/types"

const art: Record<View, string> = { harbour, coast, alps }

const frame = "absolute bg-[#0b0e18]"

/** The view out the window behind every page (docs/design/loft.md §5), under a dim: Home's (§4.2) unless the page asks for another. */
export function LoftView({
  view = "harbour",
  dim = "rgb(8 22 34 / 0.2)",
}: {
  view?: View
  dim?: string
}) {
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 -z-10 overflow-hidden bg-background"
    >
      <img
        src={art[view]}
        alt=""
        className="absolute inset-0 size-full object-cover object-bottom"
      />
      <div className="absolute inset-0 bg-[radial-gradient(130%_100%_at_50%_35%,transparent_55%,rgb(5_7_15/0.5)_100%)]" />
      <div className="hidden md:block">
        <div className={`${frame} inset-x-0 top-0 h-3.5`} />
        <div className={`${frame} inset-x-0 top-[22%] h-1.5 opacity-85`} />
        <div
          className={`${frame} inset-y-0 left-1/3 w-2.5 -translate-x-1/2 opacity-90`}
        />
        <div
          className={`${frame} inset-y-0 left-2/3 w-2.5 -translate-x-1/2 opacity-90`}
        />
        {/* A background, not an <img>, so phones never download it */}
        <div
          className="absolute -bottom-5 -left-7.5 h-85 w-75 bg-contain bg-no-repeat"
          style={{ backgroundImage: `url(${plant})` }}
        />
      </div>
      <div className="absolute inset-0" style={{ background: dim }} />
    </div>
  )
}
