---
title: Make the Loft work on phones
created: 2026-10-28
---

**Won't do (2026-12-05):** the phone screens are the conversation, voice and publish sheet, which the Loft no longer has ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). The read-only views in [add-site-pages-view](../someday/add-site-pages-view.md) should still work at phone widths.

Build the phone screens: home, conversation, voice and the publish sheet. The input sits at the bottom within thumb reach, and the view has no window frame. Make the Loft installable as a web app, and send a notification when a draft is ready to publish or new enquiries arrive.

Done when screens D to G work at 390px wide and a notification opens the right screen.

Related: [Loft design spec §8](../../docs/design/loft.md#8-screens), [build-loft-home-screen](build-loft-home-screen.md), [add-loft-voice-input](add-loft-voice-input.md)
