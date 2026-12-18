---
name: laros-ui
description: Use for LarOS web UI and UX work on screens, windows, dialogs, navigation, layouts, visual consistency or design-system components. Match the shipped React interface across desktop, tablet and phone.
---

# LarOS interface work

Start with the relevant feature in `docs/features/`, the Web UI rules in `AGENTS.md`, and `docs/features/design-system.md`. Compare the requested flow with the closest working screen. Inspect its layout, loading and empty states, interaction, visible labels and both translations. Follow existing conventions unless the request changes them.

- Check `web/src/design/index.ts` and its components first. Use the public `@/design` exports. Look at `apps/settings/Settings.tsx` for navigation and `apps/installed/settings/SettingsSheet.tsx` for multi-page forms under `web/src`. Preserve server permissions and validation.
- Compose existing primitives. Use Dialog for short tasks and Sheet for long forms with reachable actions. Choose controls by available pane width. Use ChoiceField for mutually exclusive options where segments may overflow. Keep real links navigable and give icon controls accessible names.
- Inspect `web/src/design/tokens/` before styling. Use semantic colors, spacing and shape tokens, including focus, hover and dark mode. Apply the shared continuous shape to noncircular surfaces. Reserve the circle token for circles. Keep safe insets separate from header height. If the DS lacks a role or reusable control, add it there with tests and documentation.
- Review with the bundled web-design-guidelines, accessibility and React composition skills. Exercise keyboard and touch, long Portuguese labels, reduced motion and display densities. Keep focus visible after navigation, with no action hidden behind the Dock, resizing strips or a fixed footer.
- Run `npm --prefix web run lint:design` and the relevant unit and production browser checks from `docs/testing.md`. Compare screenshots at 390, 820 and 1440 px, including a narrow desktop window when appropriate. Report concrete observations and distinguish emulation from physical-device testing.
