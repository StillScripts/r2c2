---
name: faq-section
description: Build a frequently asked questions (FAQ) section for a business's website. Use it when adding or rewriting an FAQ, or when a page needs to answer what customers ask before they call or book.
---

# FAQ section

An FAQ answers what's stopping a customer from booking, in the order they'd ask, so they don't have to ring first.

## When to use one

Use one when customers ask the same things before they buy, and the answers are too detailed for the rest of the page.

Leave it out when:

- you only have one or two questions. Answer them where they come up, such as the price beside the service.
- the answers would repeat the page above. Fix that section instead.
- you'd have to invent the questions. Ask the owner first.

## Find out first

Read the site's pages for answers it already gives. Then ask the owner, in one message:

1. What do people ask on the phone or in emails, in their own words?
2. What makes someone hesitate, or choose someone else?
3. What do customers get wrong, so that a job or a visit goes badly?
4. What are the answers? You need prices or ranges, times, areas, and what's included.

Prices, times, guarantees, qualifications, insurance and policies come from the owner. A made-up answer on a business's site is a promise they have to keep.

When an answer is missing, ask for it. If the owner can't give it yet:

- **People ask it often:** keep the question, say what you do know, and send them to the phone. "Ring us and we'll tell you" is honest. Dropping it hides the thing they came for.
- **You only suspect they'd ask:** leave it out.

Either way, tell the owner which answers are missing.

Safety, medical and legal advice comes from the owner too, or from an official source they've agreed to. If a question needs some, such as what to do about a gas smell, ask what they tell callers. Don't publish a page that names something dangerous until it says what to do.

You can suggest likely questions for the trade to help the owner remember. Say that they're suggestions.

## What makes it work

- **Write the customer's question.** "Will it hurt?" is better than "What pain management options are available?". Nobody asks "Why choose us?".
- **Answer in the first sentence.** Give the yes, the price or the time, then the detail. "Yes" and "It depends on the pipe" are both fine starts. "Great question" isn't.
- **Keep each answer to one to three sentences.** A longer one probably needs its own page, so give the short version and link to it.
- **Put the biggest worry first.** Order by what stops people, with paperwork last.
- **Be honest about the awkward ones.** The call-out fee, the waiting list and what you don't do build more trust than another easy answer.
- **Four to eight questions** is usual. Past ten, group them under headings or split them across the pages they belong to.
- **Add to the page.** If the services section already gives the price, answer the question behind it: what it includes, or what could change it.
- **Give the next step where it helps**, such as a phone link in the emergency answer. One or two are enough.

## How it changes with the business

Work these out before you write. They change the questions, their order, the tone and the layout.

- **How urgent is it?** Someone with water on the floor wants one number and one time. Someone choosing a kitchen will read.
- **What do they feel?** Fear needs calm detail about what happens. Suspicion about cost needs numbers.
- **Who's asking?** It may be a parent, a landlord or an office manager booking for someone else.
- **What do they compare?** It could be price, speed, gentleness, or whether you serve their street.

|          | Dentist                                                                                  | Plumber                                                                              |
| -------- | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| Mood     | Nervous, sometimes embarrassed                                                           | Stressed, in a hurry, wary of the bill                                               |
| They ask | Will it hurt? What does a first visit cost? I haven't been for years, is that a problem? | How soon can you come? What's the call-out fee? What should I do until you get here? |
| Tone     | Calm. Says what will happen, step by step                                                | Short and practical. Numbers first                                                   |
| Layout   | Answers open, so nobody has to go looking for reassurance                                | Emergency answers open at the top, with the rest closed and quick to scan            |

A café, a solicitor and a dog groomer will each come out differently again. If yours reads like one of these, check that the reasons are the same.

## Build it

- Use a `<section>` with an `<h2>`. The heading can be plain ("Questions people ask"), or name the worry ("Before your first visit").
- **Answers that stay open** suit up to about six questions, or any that matter to everyone. Use an `<h3>` and a `<p>` for each.
- **Answers that open and close** suit a longer list that people scan. Use `<details>` with the question in `<summary>`, which must come first inside it. No script is needed. Add `open` to the most important one. Give each the same `name` only if opening one should close the others, which makes answers hard to compare.
- Mix open and closed answers only when a reader can see why, such as urgent ones above and the rest below.
- Don't hide an answer that everyone needs, such as an emergency number.
- Keep lines short enough to read, with `max-w-prose` or a narrow column. A full-width FAQ on a desktop screen is hard to follow.
- Style it with the site's own classes and tokens from `get_theme`. The samples use the example theme from the server's instructions, so their classes may not exist on your site.
- Tailwind takes the underline off links. If the theme doesn't style them, add `underline` to links in text.
- Tailwind's `open:` variant styles an open `<details>`. Avoid `group` on it: `group` alone has no CSS, so it gets a warning.
- If the same questions belong on several pages, save them as a shared part.

## Samples

Two invented businesses. Look at how the questions, order and layout follow from the customer. Don't reuse their words, prices or layout.

**A driving school.** The learner is nervous and a parent is paying, so six answers stay open in two columns, with nerves first and paperwork last.

```html
<section class="section grid gap-10 md:grid-cols-3">
  <div class="flex flex-col gap-4">
    <h2 class="headline">Before your first lesson</h2>
    <p class="text-muted">
      Something else on your mind? Ring
      <a href="tel:+61255501234" class="underline">02 5550 1234</a> and ask for
      Priya.
    </p>
  </div>
  <div class="grid gap-8 md:col-span-2 md:grid-cols-2">
    <div>
      <h3 class="font-semibold">
        I've never sat behind a wheel. Is that okay?
      </h3>
      <p>
        Yes, most people haven't. We start in an empty car park, and you won't
        see traffic until you've asked to.
      </p>
    </div>
    <div>
      <h3 class="font-semibold">What if I panic?</h3>
      <p>
        Your instructor has a brake too, and can stop the car at any time.
        You'll pull over, breathe, and go again when you're ready.
      </p>
    </div>
    <div>
      <h3 class="font-semibold">Will I have the same instructor every time?</h3>
      <p>
        Yes. If they're sick we'll ring you and offer to move the lesson, so you
        never meet a stranger at the kerb.
      </p>
    </div>
    <div>
      <h3 class="font-semibold">What does a lesson cost?</h3>
      <p>
        $85 an hour, or $400 for five. Pick-up from home or school is included
        within 10 km.
      </p>
    </div>
    <div>
      <h3 class="font-semibold">Can a parent sit in the back?</h3>
      <p>
        Yes, and it helps when you practise together later. We ask them to save
        their comments for the end.
      </p>
    </div>
    <div>
      <h3 class="font-semibold">Do I need my learner's permit first?</h3>
      <p>
        You do. Bring it to every lesson, because we can't start the car without
        seeing it.
      </p>
    </div>
  </div>
</section>
```

**A locksmith.** Someone locked out gets the number and the time straight away. Everything else is one line each until opened.

```html
<section class="section flex flex-col gap-8">
  <div class="card">
    <h2 class="headline">Locked out right now?</h2>
    <p>
      Ring
      <a href="tel:+61755505678" class="font-semibold underline">07 5550 5678</a
      >. We answer all night and reach most of the northside within 40 minutes.
      Have some ID ready that shows the address.
    </p>
  </div>
  <div class="max-w-prose">
    <h2 class="font-semibold">Everything else</h2>
    <details class="border-line border-b py-4" open>
      <summary class="cursor-pointer font-semibold">
        What will a lockout cost?
      </summary>
      <p class="pt-2">
        $140 on weekdays, $220 at night and on weekends. That covers the trip
        and opening the door. A new lock is extra, and you'll hear the price
        first.
      </p>
    </details>
    <details class="border-line border-b py-4">
      <summary class="cursor-pointer font-semibold">
        Will you have to drill the lock?
      </summary>
      <p class="pt-2">
        Rarely. We pick most house locks. If it needs drilling, we'll show you
        why before we start.
      </p>
    </details>
    <details class="border-line border-b py-4">
      <summary class="cursor-pointer font-semibold">
        I rent. Can I book you myself?
      </summary>
      <p class="pt-2">
        To get back in, yes. To change a lock, get your agent's okay first,
        because they need a copy of the key.
      </p>
    </details>
    <details class="border-line border-b py-4">
      <summary class="cursor-pointer font-semibold">Do you do cars?</summary>
      <p class="pt-2">
        We open them, but we don't cut car keys. Your dealer can.
      </p>
    </details>
  </div>
</section>
```

## Before you save

- Every fact, promise and piece of advice came from the owner or the site.
- Every question the owner says people ask is there.
- Each answer's first sentence answers the question.
- The first question is the one most likely to stop someone.
- The layout suits this business's customers, and isn't a sample with new words.
- Swap in a competitor's name. If every answer still holds, the section is too general, so ask the owner for something more specific.
