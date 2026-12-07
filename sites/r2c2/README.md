# R2C2 marketing site

The source of the R2C2 marketing site, the first site on R2C2.

- `theme.css` is the site's theme. It starts by resetting Tailwind's default colours, fonts, radii and shadows, so the page can only use the site's own: `@theme` tokens (colours, fonts, radii, type sizes, page width), base styles, and the component classes the page uses (`section`, `btn`, `card`, `tile` and the rest).
- `index.html` is the home page. Every class in it is a theme token or a component class, so `packages/html` checks it against the house rules (SPEC §12) in `src/sites.test.ts`.

The page uses system fonts and no images until sites can upload media. The contact section is a `<site-form name="contact">`, so enquiries land in the Loft inbox.

## Loading it into the Loft

With the pipeline Worker running (`vp run --filter pipeline dev`), seed the database, which makes `test@example.com` and the `r2c2` site, then load the theme and every `*.html` page (`index.html` is `/`, `about.html` would be `/about`):

```bash
cd apps/server
cargo run -- db:seed
cargo run -- site:import r2c2 ../../sites/r2c2 --publish
```

Without `--publish`, the pages load as drafts only. Importing again overwrites the drafts, not what's live, unless `--publish` is given. To load it into production, see step 9 of [`docs/deploy.md`](../../docs/deploy.md).
