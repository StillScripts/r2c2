---
name: services-section
description: Build a section showing what a business offers, such as services, treatments, packages or a price list. Use it when adding or rewriting how a page presents what customers can buy or book.
---

# Services section

This section helps a customer find their own problem in what the business does, then tells them what it costs or what to do next.

## When to use it

Use it when there's more than one thing to buy and people need to pick. If the business does one thing, describe it properly in ordinary text. If there are more than about ten services, group them here and give the main ones pages of their own.

## Find out first

Read the site for what's listed already. Then ask the owner, in one message:

1. What do people book most, and what would you like more of?
2. What do customers call each thing? What do they say when they ring?
3. What does each one cost, or start from? How long does it take, and what's included?
4. What do people often mix up or book by mistake?
5. What don't you do?

Prices, times, inclusions and qualifications come from the owner. If a price isn't known, leave it out or say how it's worked out, and tell the owner what's missing. Never write "from $…" with a guess. If two prices look odd side by side, such as a first visit that costs less than a regular one, ask why and explain it.

## What makes it work

- **Name things as customers do.** "Blocked drains" is what people search for. "Hydro-jetting" goes in the description, if anywhere.
- **Describe what they get.** One or two sentences: what happens, who it's for, what's different afterwards.
- **Give prices if the owner will.** A price, a range or "we quote after a look, and the look is free" are all useful. With nothing, people tend to assume it's expensive.
- **Put first what most people came for.** Give it more room. Services rarely matter equally, so a grid of identical boxes often hides the answer.
- **Help them choose.** If two are easily confused, say who each is for.
- **Say what isn't offered**, when people often ask. It saves everyone a call.
- **Spend the words on the work.** Say what gets done before saying what to have ready when they ring.
- **Skip filler.** "Tailored solutions" and "high-quality service" can go. So can an icon for every item.

## How it changes with the business

- **Do they know what they need?** If so, make it quick to scan, like a menu. If not, organise by their problem or situation, and guide them.
- **Is it a set price or a quote?** Set prices suit a table or a list. Quotes suit a description and a way to ask.
- **Do they buy once, or keep coming back?** Regulars want the price list. First-timers want to know what happens.
- **What does choosing wrong cost them?** The more it matters, the more help the section should give.

|               | Dentist                                                              | Plumber                                             |
| ------------- | -------------------------------------------------------------------- | --------------------------------------------------- |
| They think in | Reasons for a visit: a check-up, a sore tooth, a child's first visit | Symptoms: no hot water, a blocked drain, a leak     |
| Organise by   | What's going on for the patient, with treatments named inside        | How urgent it is, then the job                      |
| Prices        | Set fees for routine visits, and a written quote for the rest        | The call-out fee once, then how jobs are priced     |
| Watch for     | Clinical words that frighten people, and claims about results        | A long list of everything, where nothing stands out |

## Build it

- Use a `<section>` with an `<h2>`, and an `<h3>` for each service.
- **Pick the shape from the content:**
  - a `<table>` when people compare the same facts across rows, such as price by size. Use `<th scope="col">` and `<th scope="row">`.
  - a `<dl>` or a list for a menu of short items.
  - one large item and several small ones when one matters most.
  - cards when each needs a few sentences and they really are equals.
- If a service has its own page, link its name. Say where the link goes; "Learn more" five times over helps nobody.
- Check wide tables at phone size. Three short columns fit. For more, put the detail under the name.
- If a service leads to a form or a phone call, put one action at the end of the section, unless each one is booked differently.
- Style it with the site's own classes and tokens from `get_theme`. The samples use the example theme from the server's instructions, so their classes may not exist on your site.

## Samples

Two invented businesses. Look at how the grouping, detail and layout follow from the customer. Don't reuse their words, prices or layout.

**A bookkeeper.** Owners don't know which service they need, so it starts from their situation. The common one gets the most room.

```html
<section class="section flex flex-col gap-10">
  <h2 class="headline">Where are your books at?</h2>
  <div class="grid gap-10 md:grid-cols-5">
    <div class="flex flex-col gap-4 md:col-span-3">
      <h3 class="font-semibold">
        I'm behind, and there's a letter from the tax office
      </h3>
      <p class="max-w-prose">
        This is most of our work. Send us the shoebox, the bank login or the
        half finished spreadsheet. We'll tell you within three days how far
        behind you are and what it'll cost to fix, then talk to the tax office
        for you.
      </p>
      <p class="font-semibold">
        Catch-ups are usually $900 to $2,400, fixed before we start
      </p>
      <div>
        <a href="#contact" class="btn btn-primary">Tell us how bad it is</a>
      </div>
    </div>
    <div class="border-line flex flex-col gap-8 border-l pl-6 md:col-span-2">
      <div>
        <h3 class="font-semibold">I'm up to date and sick of doing it</h3>
        <p>
          We take over each week: bills, invoices, wages and your quarterly
          statement. From $320 a month.
        </p>
      </div>
      <div>
        <h3 class="font-semibold">I'm just starting</h3>
        <p>
          A two hour set-up, so you never end up in the first group. $280, with
          a check-in after a month.
        </p>
      </div>
    </div>
  </div>
  <p class="text-muted">
    We don't do personal tax returns. Ask us for a good accountant.
  </p>
</section>
```

**A dog groomer.** People know what they want and need the price for their dog, so it's one table.

```html
<section class="section flex flex-col gap-6">
  <h2 class="headline">Prices by the size of your dog</h2>
  <table class="w-full text-left">
    <caption class="pb-4 text-left text-muted">
      Every visit includes a nail trim and an ear clean.
    </caption>
    <thead>
      <tr class="border-ink border-b">
        <th scope="col" class="py-3">Dog</th>
        <th scope="col" class="py-3">Wash and dry</th>
        <th scope="col" class="py-3">With a clip</th>
      </tr>
    </thead>
    <tbody>
      <tr class="border-line border-b">
        <th scope="row" class="py-3">Under 10 kg</th>
        <td class="py-3">$45</td>
        <td class="py-3">$80</td>
      </tr>
      <tr class="border-line border-b">
        <th scope="row" class="py-3">10 to 25 kg</th>
        <td class="py-3">$60</td>
        <td class="py-3">$105</td>
      </tr>
      <tr class="border-line border-b">
        <th scope="row" class="py-3">Over 25 kg</th>
        <td class="py-3">$75</td>
        <td class="py-3">$135</td>
      </tr>
    </tbody>
  </table>
  <p class="max-w-prose">
    Matted coat? It takes longer, so we'll look first and tell you the extra,
    usually $20 to $40. Puppies under six months get a half price first visit,
    so they learn it isn't scary.
  </p>
</section>
```

## Before you save

- A customer could point to the one that's for them.
- Every price, time and inclusion came from the owner or the site.
- The most wanted service is the easiest to find.
- The layout suits this business's customers, and isn't a sample with new words.
- Swap in a competitor's name. If nothing would need to change, add what only this business does.
