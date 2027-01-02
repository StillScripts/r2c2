---
name: site-theme
description: Write or change a site's theme, or add CSS that only one page needs. Use it to set up a new site's look, rebrand a site, bring in HTML with its own styles, or fix a class that does nothing.
---

# Site theme

Every page on a site takes its look from one theme, so a rebrand is a change to the theme and not an edit to every page. `get_theme` reads it, and `update_theme` replaces it all (owners only).

## The theme

It's Tailwind CSS v4 input (not plain CSS), at most 100 KB:

- `@theme { … }` declares tokens: `--color-brand: #2f3bff;` makes `bg-brand`, `text-brand` and `border-brand`. `--font-sans`, `--radius-md`, `--text-title` and `--container-page` work the same way. Tailwind's defaults are there too unless reset: start the block with `--color-*: initial;`, `--font-*: initial;`, `--radius-*: initial;` and `--shadow-*: initial;` so the site uses only its own.
- `@layer base { … }` styles plain elements, such as `body` and `a`.
- `@utility name { … }` declares a component class, such as `btn`, `card` or `section`. Nesting (`&:hover { … }`) works inside it.
- Web fonts can't load, so use system fonts.

To change one thing, send back the whole theme from `get_theme` with that one change. It reaches each live page when that page is next published.

## Classes on a page

- Prefer component classes to long strings of utilities. An element with more than eight utility classes and no component class gets a `prefer-components` warning.
- Small layout utilities (`flex`, `gap-4`, `grid`, `md:grid-cols-3`) alongside a component class are fine.
- A class the theme can't compile gets an `unknown-class` warning, since it does nothing.

## Plain CSS on a page

For something only one page needs, or HTML brought from elsewhere, a page or a shared part can hold plain CSS in `<style>` blocks and `style` attributes. Publishing moves it to the page's stylesheet, after the theme, so it wins over the theme's classes.

- `<style>` takes no attributes. The CSS in it applies to the whole page, even when it's in a part, so start a part's class names with the part's name.
- Use the theme's variables, such as `var(--color-brand)`, so a rebrand reaches it. Tailwind's own syntax (`@theme`, `@utility`, `@apply`, `theme()`) only works in the theme.
- No `@import` and no web fonts. `url()` can only load the site's images, by their `/assets/` path. `data:` images are refused.

## Example

A small theme, cut down from the R2C2 site's own:

```css
@theme {
  --color-*: initial;
  --font-*: initial;
  --radius-*: initial;
  --shadow-*: initial;

  --color-ink: #0e1116;
  --color-muted: #5a6170;
  --color-line: #d9dce3;
  --color-paper: #f4f5f7;
  --color-white: #ffffff;
  --color-brand: #2f3bff;
  --color-brand-deep: #1d26b8;

  --font-sans: "Helvetica Neue", Arial, system-ui, sans-serif;
  --radius-md: 6px;
  --text-title: clamp(2.125rem, 4vw, 3.25rem);
  --text-title--line-height: 1.05;
  --container-page: 72rem;
}

@layer base {
  body {
    background: var(--color-paper);
    color: var(--color-ink);
    font-family: var(--font-sans);
    line-height: 1.55;
  }
}

@utility section {
  max-width: var(--container-page);
  margin-inline: auto;
  padding: 4rem 1.5rem;
}

@utility headline {
  font-size: var(--text-title);
  line-height: var(--text-title--line-height);
  font-weight: 800;
  text-wrap: balance;
}

@utility btn {
  display: inline-flex;
  align-items: center;
  padding: 0.875rem 1.25rem;
  border: 1.5px solid var(--color-ink);
  border-radius: var(--radius-md);
  font-weight: 600;
  text-decoration: none;
}

@utility btn-primary {
  border-color: var(--color-brand);
  background: var(--color-brand);
  color: var(--color-white);
  &:hover {
    background: var(--color-brand-deep);
  }
}

@utility card {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
  padding: 1.5rem;
  background: var(--color-white);
  border: 1px solid var(--color-line);
  border-radius: var(--radius-md);
}

@utility field {
  width: 100%;
  padding: 0.75rem;
  border: 1px solid var(--color-line);
  border-radius: var(--radius-md);
  background: var(--color-white);
}
```

A home page built on it:

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Harbour Bakery: bread by the water</title>
    <meta
      name="description"
      content="Sourdough, pastries and coffee, baked each morning on the harbour."
    />
  </head>
  <body>
    <main>
      <section class="section flex flex-col gap-6">
        <h1 class="headline">Bread by the water, baked each morning</h1>
        <p class="text-muted">Sourdough, pastries and coffee on the harbour.</p>
        <div>
          <a href="#visit" class="btn btn-primary">Plan a visit</a>
        </div>
      </section>

      <section class="section grid gap-4 md:grid-cols-3">
        <h2 class="sr-only">What we bake</h2>
        <article class="card">
          <h3 class="font-semibold">Sourdough</h3>
          <p class="text-muted">A two-day ferment, baked before dawn.</p>
        </article>
        <article class="card">
          <h3 class="font-semibold">Pastries</h3>
          <p class="text-muted">
            Laminated by hand, with butter from the valley.
          </p>
        </article>
        <article class="card">
          <h3 class="font-semibold">Coffee</h3>
          <p class="text-muted">Roasted down the road, poured all day.</p>
        </article>
      </section>

      <section id="visit" class="section flex flex-col gap-6">
        <h2 class="headline">Order ahead</h2>
        <site-form name="order">
          <form
            method="post"
            action="/_api/forms/order"
            class="flex flex-col gap-4"
          >
            <label for="order-name" class="font-semibold">Name</label>
            <input
              id="order-name"
              name="name"
              type="text"
              required
              autocomplete="name"
              class="field"
            />
            <label for="order-email" class="font-semibold">Email</label>
            <input
              id="order-email"
              name="email"
              type="email"
              required
              autocomplete="email"
              class="field"
            />
            <label for="order-message" class="font-semibold"
              >What would you like?</label
            >
            <textarea
              id="order-message"
              name="message"
              required
              rows="4"
              class="field"
            ></textarea>
            <div>
              <button type="submit" class="btn btn-primary">Send order</button>
            </div>
          </form>
        </site-form>
      </section>
    </main>
    <footer class="section text-muted">
      <p>Harbour Bakery, open every day from 7am.</p>
    </footer>
  </body>
</html>
```
