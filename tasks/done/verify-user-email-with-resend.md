---
title: Verify a user's email with Resend
created: 2026-12-06
completed: 2026-12-06
---

Send a verification link through Resend when someone signs up, and keep the Loft (home, sites, pages, access tokens) behind a verified email. Unverified users land on a "check your inbox" page that can send a new link; sign-out still works. Verification emails follow `RESEND_TEST_MODE` like enquiry emails, so while it's on they go to Resend's test inbox and nobody can verify.

Done when feature tests cover sign-up sending the link, the gate, resending, opening the link, and test mode.

Related: [add-social-sign-in-and-verification](../someday/add-social-sign-in-and-verification.md), [send-enquiry-email-notifications](../done/send-enquiry-email-notifications.md)
