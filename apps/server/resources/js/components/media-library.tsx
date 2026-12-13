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
import { Button, buttonVariants } from "@workspace/ui/components/button"
import { cn } from "@workspace/ui/lib/utils"
import { ImageUp, Trash2 } from "lucide-react"
import { useId } from "react"

import { CopyButton } from "@/components/copy-button"

export type MediaSummary = {
  url: string
  name: string
  width: number
  height: number
  bytes: number
}

const size = new Intl.NumberFormat(undefined, {
  style: "unit",
  unit: "kilobyte",
  maximumFractionDigits: 0,
})

/** Deletes an image, after a confirm. The server refuses one any page or the theme could still show. */
function DeleteButton({ slug, image }: { slug: string; image: MediaSummary }) {
  const file = image.url.slice("/assets/".length)

  return (
    <AlertDialog>
      <AlertDialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon"
            aria-label={`Delete ${image.name}`}
          />
        }
      >
        <Trash2 strokeWidth={1.8} />
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete {image.name}?</AlertDialogTitle>
          <AlertDialogDescription>
            It's removed from the library for good. An image a page uses, now or
            in an earlier version, can't be deleted.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Form
          action={`/sites/${slug}/media/${file}`}
          method="delete"
          options={{ preserveScroll: true }}
        >
          {({ errors, processing }) => (
            <>
              {errors.media && (
                <p role="alert" className="text-[13px] text-destructive">
                  {errors.media}
                </p>
              )}
              <AlertDialogFooter>
                <AlertDialogCancel>Cancel</AlertDialogCancel>
                <AlertDialogAction
                  type="submit"
                  variant="destructive"
                  disabled={processing}
                >
                  {processing ? "Deleting…" : "Delete"}
                </AlertDialogAction>
              </AlertDialogFooter>
            </>
          )}
        </Form>
      </AlertDialogContent>
    </AlertDialog>
  )
}

/** A site's images, with an upload: pages use them by their /assets/ URL (ADR-043). Owners can
 * delete one nothing uses. */
export function MediaLibrary({
  slug,
  host,
  media,
  canDelete,
}: {
  slug: string
  host: string
  media: MediaSummary[]
  canDelete: boolean
}) {
  const input = useId()

  return (
    <section
      aria-labelledby="media-heading"
      className="flex w-full max-w-xl flex-col gap-4 rounded-[26px] p-5 text-left glass md:p-6"
    >
      <div className="flex items-center justify-between gap-3">
        <h2 id="media-heading" className="font-serif text-2xl">
          Media
        </h2>
        <Form
          action={`/sites/${slug}/media`}
          method="post"
          resetOnSuccess
          options={{ preserveScroll: true }}
        >
          {({ errors, processing, submit }) => (
            <div className="flex flex-col items-end gap-2">
              <label
                htmlFor={input}
                className={cn(
                  buttonVariants({ variant: "glass", size: "pill" }),
                  "cursor-pointer has-focus-visible:ring-3 has-focus-visible:ring-ring/30",
                  processing && "pointer-events-none opacity-50"
                )}
              >
                <input
                  id={input}
                  type="file"
                  name="file"
                  accept="image/webp,image/avif,image/png,image/jpeg,image/gif"
                  className="sr-only"
                  disabled={processing}
                  onChange={() => submit()}
                />
                <ImageUp strokeWidth={1.8} />
                {processing ? "Uploading…" : "Upload an image"}
              </label>
              {errors.file && (
                <p
                  role="alert"
                  className="text-right text-[13px] text-destructive"
                >
                  {errors.file}
                </p>
              )}
            </div>
          )}
        </Form>
      </div>

      {media.length > 0 ? (
        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3">
          {media.map((image) => (
            <li
              key={image.url}
              className="flex min-w-0 flex-col gap-2 rounded-2xl bg-fill-1 p-2"
            >
              <img
                src={`https://${host}${image.url}`}
                alt=""
                loading="lazy"
                width={image.width}
                height={image.height}
                className="aspect-square w-full rounded-xl bg-black/20 object-contain"
              />
              <div className="flex min-w-0 flex-col px-1">
                <span className="truncate text-[13px] font-medium">
                  {image.name}
                </span>
                <span className="text-xs text-muted-foreground">
                  {image.width} × {image.height} ·{" "}
                  {size.format(image.bytes / 1000)}
                </span>
              </div>
              <div className="flex items-center justify-between gap-1">
                <CopyButton
                  text={image.url}
                  label={`Copy the URL of ${image.name}`}
                />
                {canDelete && <DeleteButton slug={slug} image={image} />}
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-[15px] leading-normal text-muted-foreground">
          No images yet. Upload one here, or ask your assistant to add one.
          Pages use an image by its URL.
        </p>
      )}
    </section>
  )
}
