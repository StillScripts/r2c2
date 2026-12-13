---
title: Switch the email sender to noreply and keep mail out of junk
created: 2026-12-13
completed: 2026-12-13
---

Send enquiry and verification emails from `noreply@mail.lofty.page` instead of `enquiries@`, and do what we can to keep them out of junk folders: the first verification email landed in Outlook's Junk. Code and templates get the sending-side fixes; DNS changes (DMARC) are written up in `docs/deploy.md`, since they're made in Cloudflare's dashboard.

Related: #80, [verify-user-email-with-resend](../done/verify-user-email-with-resend.md)
