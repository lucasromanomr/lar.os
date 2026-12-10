# 0002. Clean-room rewrite, with no Home io code

**Status:** accepted, 2026-12-10.

**Context.** Lucas wants a system of his own, inspired by Home io and CasaOS/ZimaOS, without Home io's AGPL-3.0 license. Code translated or adapted from Home io would be a derivative work and would inherit the AGPL.

**Decision.** Nothing from Home io comes in here: no code, no CSS, no interface text, translations, icons or tests. For each feature, a behaviour description is written first, in our own words, in `docs/features/<feature>.md`, and the implementation starts from it. CasaOS (Apache-2.0) may be reused with its notice. Credits live in `CREDITS.md`.

**Consequences.** The interface is also written from scratch. Ideas, flows and feature names may be the same; the expression (code, styles, text) may not. This is not legal advice.
