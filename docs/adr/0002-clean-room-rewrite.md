# 0002. Clean-room rewrite

**Status:** accepted, 2026-12-10.

**Context.** LarOS must remain independent of the AGPL-3.0 project identified in [Credits](../../CREDITS.md). Translated or adapted source can carry the same licensing requirements.

**Decision.** Do not reuse code, CSS, interface text, translations, icons or tests from that project or its forks. Write a behavior description in `docs/features/<feature>.md` before each implementation. Keep attribution and copyright notices for materials reused under Apache-2.0.

**Consequences.** The interface is also written from scratch. Ideas, flows and feature names may be the same; the expression (code, styles, text) may not. This is not legal advice.
