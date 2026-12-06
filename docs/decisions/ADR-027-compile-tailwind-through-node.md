# ADR-027: Compile Tailwind through packages/html in Node

## Status

Superseded by [ADR-039](ADR-039-run-the-html-pipeline-in-a-worker.md)

## Date

2026-12-04

## Context

Each published page gets its own CSS, compiled by Tailwind v4 from the site theme plus the classes on that page (`packages/html/src/css.ts`). Tailwind also checks drafts: `invalidClasses` refuses classes that compile to nothing (used by `checkPage`), and `themeProblem` accepts a theme only when it compiles. Tailwind's compiler is JavaScript, and Rust has no equivalent. `lightningcss` parses and minifies CSS but doesn't run Tailwind.

The Laravel Rust app already needs Node, to build its frontend. In the spike, Rust called `compileCss` as a Node process through `laravel::process::Process`, with JSON over stdin and stdout. For the r2c2 home page and its real theme, that produced byte-identical CSS (23,365 bytes, hash `2b78f6d986065ac6`) in under a second per call.

## Decision

Keep Tailwind in `packages/html`, and add a small command-line entry there that reads a JSON request on stdin (compile a page, list invalid classes, or check a theme) and writes JSON on stdout. The Rust app calls it with `Process::new` and a timeout. Rust handles everything else in the pipeline: parsing, sanitising, element IDs and release rewrites.

**Amended 2026-12-05:** the entry also runs html-validate's structure rules (`validateStructure`), the fourth request. They rest on html-validate's accessibility logic, so porting them would drift, and a save already calls Node for the class check. In Rust, the `NodePipeline` trait in `src/html/node.rs` covers all four requests.

## Alternatives Considered

### The Tailwind standalone CLI

- Pros: one binary, no Node
- Cons: compiles files, not the design-system checks; it would have to be fetched and pinned per platform, and its output would need checking against ours
- Rejected: covers only part of the job, and Node is there anyway

### Compile in the editor and check on the server

- Pros: no server-side compile
- Cons: the server can't trust CSS from the browser, so it would have to compile it anyway
- Rejected: moves the work without removing it

### Lightning CSS alone

- Pros: already a Rust crate, and Tailwind v4 itself uses it
- Cons: Tailwind uses it only for the last step (minifying, vendor prefixes, lowering new syntax). Reading `@theme` and `@utility`, generating utilities from a page's classes and spotting invalid classes all happen in Tailwind's JavaScript compiler, before Lightning CSS sees any CSS. Tailwind's Rust part (Oxide) only scans files for class names.
- Rejected: it can't compile Tailwind input. The Rust app may still use it to minify compiled CSS later.

### Port Tailwind's compiler to Rust

- Rejected: too large, and it would drift from upstream

## Consequences

- The CSS hashes stay identical to today's, so parity checks compare like with like.
- Each call starts a Node process (under a second). That's fine for publish and saves. If the editor's live checks feel slow, move to one long-running Node worker that takes requests over stdin.
- Production needs Node on the VM, which the frontend build already requires.
- Node is there only for Tailwind's compiler and html-validate's structure rules; everything else is Rust. Tailwind stays first-party because AI agents write it well and each page carries its own styling (decided 2026-12-05). If a way to compile Tailwind in Rust appears, port the structure rules and drop Node from the server: the `NodePipeline` trait is the only seam to replace.
- `packages/html` keeps its Tailwind code after Convex goes. Its other parts (sanitiser, IDs, forms) move to Rust and can be deleted then.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Related: [ADR-018](ADR-018-start-sites-from-tailwind-defaults.md)
