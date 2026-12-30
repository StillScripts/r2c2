---
name: hero-section
description: Build the hero, the first section of a business's home page or landing page. Use it when adding or rewriting the top of a page, its main headline, or its main button.
---

# Hero section

The hero tells a visitor they're in the right place and gives them one thing to do. They may only read this far.

## When to use one

Use one on the home page, and on a page people reach from an ad or a search. An inner page, such as prices or an article, usually needs only a clear `<h1>` and to get on with it.

## Find out first

Read the site for what's already there. Then ask the owner, in one message:

1. What do you do, who for, and where?
2. What should a visitor do first: ring, book, visit, or look at your work?
3. Why do customers say they picked you?
4. What can you back up? It could be years in business, a licence, a guarantee, or a real review you may quote.
5. Do you have a photo of your work, your place or your people?

Don't invent ratings, customer numbers, awards, years or guarantees. If the owner has no proof to give, a clear description of the job and the area is enough.

## What makes it work

- **Say what it is.** The headline and the line under it should tell a stranger the trade, the place and the reason to stay. "Welcome", "Excellence in every detail" and "Your trusted partner" say none of that.
- **Find the headline in what customers say.** Good sources are the result they want, the worry they arrive with, or what this business does that others nearby don't. Write five and read them aloud. Keep the one only this owner could use.
- **Check how the headline could be misread.** "We stop if the price changes" could sound like walking off the job.
- **One main action.** Name what happens: "Ring us now", "Book a check-up", "See the menu". A second link is fine if it's quieter, and for people who aren't ready.
- **Two sentences at most** between the headline and the action.
- **Proof belongs close to the action** when it's real and specific, such as a licence number for a trade, or opening hours for a shop.
- **Leave things out.** A hero doesn't need a small label above the headline, a row of icons or three statistics. Add something only if a customer would miss it.

## How it changes with the business

- **What brings them here?** A burst pipe, a birthday and a sore tooth lead to different first sentences.
- **How fast do they decide?** If it's now, the phone number is the hero. If it takes weeks, show the work and invite them to look.
- **What has to be believed?** It could be that you're close, gentle, licensed, or have good taste. The hero should show that one thing.
- **Does it need a picture?** If people buy with their eyes, a real photo does most of the work. If they buy speed or trust, words and a number may do better than a stock photo.

|              | Dentist                                                              | Plumber                                                |
| ------------ | -------------------------------------------------------------------- | ------------------------------------------------------ |
| Arrives with | Dread, or a family to organise                                       | A problem that's getting worse                         |
| Has to know  | These people are kind, nearby, and taking patients                   | Someone will come soon, and the price won't be a trick |
| Main action  | Book a visit, with ringing as the quieter option                     | Ring, with the number itself on the button             |
| Feel         | Space, softer colours from the theme, a face if there's a real photo | Compact and direct, readable on a phone in one hand    |

## Build it

- One `<h1>`, inside the first `<section>` of `<main>`. It's the page's only `h1`.
- The main action is a link styled as a button. A phone link is `<a href="tel:…">` with the number shown, so it can be read from a desktop too.
- A page this long usually needs a small header above the hero, with the name and the main action. Add links to the sections once there are three or more.
- Think about a phone first. The headline, the reason and the action should fit on its first screen.
- Vary the composition to suit the message. It could be left-aligned text with room beside it, a split with a photo, a headline with a short list of facts, or a wide photo with the words under it. Centred text over a gradient is a habit, so choose it only for a reason.
- For a photo, use one from `list_media` with its `width`, `height` and alt text describing what's in it. If there isn't one, ask, or design it to work with type alone. Don't leave a gap for a photo that may never come, or an empty box that looks like one.
- Tailwind takes the underline off links. If the theme doesn't style them, add `underline` to links in text.
- Keep words off busy photos. Put them beside or below.
- Style it with the site's own classes and tokens from `get_theme`. The samples use the example theme from the server's instructions, so their classes may not exist on your site.

## Samples

Two invented businesses. Look at how the first sentence, the action and the layout follow from the customer. Don't reuse their words, facts or layout.

**A wedding florist.** The couple is choosing months ahead, on taste. The headline takes a position, and the action is a look at the work.

```html
<section class="section grid gap-10 md:grid-cols-5">
  <div class="flex flex-col gap-6 md:col-span-3">
    <h1 class="headline">Wedding flowers that look picked that morning</h1>
    <p class="max-w-prose">
      Loose, seasonal and grown within an hour of Daylesford. We take one
      wedding a weekend, so yours has our whole cool room.
    </p>
    <div class="flex flex-wrap items-center gap-6">
      <a href="/weddings" class="btn btn-primary">See last season's weddings</a>
      <a href="#dates" class="underline">Check your date</a>
    </div>
  </div>
  <div class="border-line border-l pl-6 md:col-span-2">
    <h2 class="font-semibold">In flower for March</h2>
    <p class="text-muted">
      Dahlias, cosmos, zinnias and the first of the hydrangeas. Peonies are
      finished until November, and we won't fly them in.
    </p>
  </div>
</section>
```

**A roofer.** It's raining and they're ringing three companies. The number is the button, and the facts under it are what they'd ask.

```html
<section class="bg-white">
  <div class="section flex flex-col gap-6">
    <h1 class="headline">Roof leaking? We'll have it covered today.</h1>
    <p class="max-w-prose">
      Leaks, broken tiles and gutters across Newcastle and Lake Macquarie. Ring
      before 2 pm and we'll tarp it the same day, then quote the repair in
      writing.
    </p>
    <div>
      <a href="tel:+61255509012" class="btn btn-primary">Ring 02 5550 9012</a>
    </div>
    <dl class="border-line grid gap-4 border-t pt-6 md:grid-cols-3">
      <div>
        <dt class="text-muted">Tarp and make safe</dt>
        <dd class="font-semibold">$220, taken off the repair</dd>
      </div>
      <div>
        <dt class="text-muted">Who comes</dt>
        <dd class="font-semibold">Dale or Marnie, both licensed</dd>
      </div>
      <div>
        <dt class="text-muted">Contractor licence</dt>
        <dd class="font-semibold">000000C</dd>
      </div>
    </dl>
  </div>
</section>
```

## Before you save

- A stranger reading only the hero could say what the business does, where, and what to do next.
- Every fact came from the owner or the site.
- There's one main action, and it's the one the owner wants.
- The layout suits this business's customers, and isn't a sample with new words.
- Swap in a competitor's name. If the headline still works, it's too general, so write another.
