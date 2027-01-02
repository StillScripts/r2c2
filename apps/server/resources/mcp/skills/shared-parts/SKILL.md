---
name: shared-parts
description: Share a header, footer or call to action between a site's pages, so one change updates them all. Use it when adding or changing anything that more than one page shows.
---

# Shared parts

When more than one page has the same header, footer or call to action, keep it in a shared part, so one change updates every page. `list_parts` and `get_part` read a site's parts. `save_part` makes one or changes its draft.

## Write a part

- A part is HTML for the `<body>`, such as one `<header>` element, with every tag closed. It can't hold another part.
- Its HTML counts as part of each page that uses it, for every rule: one `h1`, headings in order, and no `id` or form name in both.
- Write links to work from any page: `/#contact`, not `#contact`.
- A link to the page being viewed gets `aria-current="page"` when it's published. Style it in the theme, with `&[aria-current="page"] { … }` inside a component class such as `nav-link`.

## Put it on a page

Place it with `<site-part name="header"></site-part>`: empty, closed, once per page, and directly inside `<body>` or a block such as `<main>`, `<section>` or `<div>`. Save the part before the pages that use it. `get_page` returns the tag, not the part's HTML.

## Put it live

- A new part goes live with the first page published with it.
- After that, a change goes live only with `publish_part`. It rebuilds every live page that uses the part, or none of them if any breaks a rule. The pages' own unpublished edits stay unpublished, but the site's current theme goes live with them.
- Preview a page that uses the part first, and publish only when the user agrees to a change on every page.

## Undo or remove it

- `rollback_part` undoes a publish. `rollback_page` brings back a page's own content and keeps the parts as they are now.
- `delete_part` works once no page uses the part.

## When a page and a part have to change together

A change such as moving the `h1` into the header can be refused both ways round. Save it as a part with a new name, move the pages to it one at a time, then delete the old one.

## Samples

Use the site's own classes from `get_theme`. These use the example theme in the `site-theme` guide.

A header:

```html
<header class="section flex flex-wrap items-center gap-6">
  <a href="/" class="font-semibold">Harbour Bakery</a>
  <nav aria-label="Main" class="flex gap-4">
    <a href="/menu">Menu</a>
    <a href="/#visit">Visit</a>
  </nav>
</header>
```

A footer:

```html
<footer class="section flex flex-col gap-2 text-muted">
  <p>Harbour Bakery, open every day from 7am.</p>
  <p>
    <a href="/menu" class="underline">See the menu</a>
  </p>
</footer>
```
