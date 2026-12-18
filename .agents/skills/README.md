# LarOS skills for Codex

Codex discovers skills in this directory. Relative links reuse the pinned copies
in [`.claude/skills`](../../.claude/skills). Follow the repository's
[`AGENTS.md`](../../AGENTS.md) when applying any skill.

| Work | Skills |
| --- | --- |
| Rust implementation and tests | `rust-best-practices`, `rust-patterns`, `rust-errors`, `rust-testing` |
| Async Rust and Tokio | `rust-async-patterns`, `async-rust`, `rust-concurrency`, `tokio-async-code-review`, `review-verification-protocol` |
| Server architecture, reviews, and Pi builds | `clean-architecture`, `domain-web`, `rust-refactor`, `m15-anti-pattern`, `rust-cross` |
| React web and TypeScript | `vercel-react-best-practices`, `vercel-composition-patterns`, `vercel-react-view-transitions`, `typescript-advanced-types` |
| Web design and accessibility | `laros-ui`, `web-design-guidelines`, `accessibility` |
| React Native or Expo | `vercel-react-native-skills` |

For the React DOM app under `web/`, apply the React guidance that fits Vite.
Use the React Native skill for work that explicitly uses React Native or Expo.
The [Android test launcher](../../android/README.md) is a native Android host
for the LarOS web panel. Frontend changes still belong in the
[React web dashboard](../../web/README.md).

The React Native skill is vendored from [Vercel's agent skills at `18e8440`](https://github.com/vercel-labs/agent-skills/tree/18e8440f8e9eebe072fe1617bf19af957e942a97/skills/react-native-skills)
under the [MIT license](vercel-react-native-skills/LICENSE).

[Project website](https://lucasromanomr.github.io/lar.os/) · [Repository README](../../README.md)
