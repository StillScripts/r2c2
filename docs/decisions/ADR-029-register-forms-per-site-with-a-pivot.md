# ADR-029: Register forms per site, with a pivot to the pages that declare them

## Status

Proposed

## Date

2026-12-04

## Context

Enquiry intake accepts only forms on a live page. Today, two live pages may declare the same form when the fields match (a footer contact form on every page). Only different definitions clash (`formClash` in `packages/backend/convex/publishing.ts`). The spec's `forms` table has one `page_id` and a unique `(site_id, name)`, so only one page could own each form, and the second page with the footer form would fail to publish.

## Decision

Keep `forms` as one row per `(site_id, name)` holding the fields, and drop `forms.page_id`. Add a `form_page` pivot (`form_id`, `page_id`, unique together) that lists the live pages declaring each form.

- **Publish:** in the publish transaction, refuse the publish when another live page declares the same form name with different fields. Otherwise upsert the form, attach this page, and detach it from forms the page no longer declares.
- **Retiring:** a form with no pivot rows is retired. Intake refuses it, and its enquiries stay attached.
- **Unpublish:** detaches the page from its forms.
- **Enquiries:** `enquiries.page_id` stays, recording the page the enquiry came from.

## Alternatives Considered

### The spec's single `page_id`

- Pros: simpler
- Cons: forbids a shared form, which existing sites use
- Rejected: a regression

### A unique `(site_id, page_id, name)` form per page

- Pros: no clash check needed
- Cons: one form name splits into several registry rows, and the inbox can't group them
- Rejected: one form should have one row and one set of enquiries

## Consequences

- Today's behaviour carries over, and the inbox still groups enquiries by form.
- The clash check is a query inside the publish transaction. SQLite's single writer (ADR-024) stops two publishes racing.
- Amends spec sections 6.10 and 8.2.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
