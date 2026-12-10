# 0003. Web interface, not GPUI

**Status:** accepted, 2026-12-10.

**Context.** The interface is used in desktop browsers and in Safari on iPhone and iPad. GPUI runs on the web only through WebAssembly on a canvas, with incomplete keyboard input, no HTML video, no password autofill and no screen reader support; native iOS is experimental.

**Decision.** Interface in React + Vite + TypeScript, served by the Rust binary, with types generated from the API DTOs. Leptos remains a future option, screen by screen. A native iOS app, if one comes, wraps the same interface with Tauri v2.

**Consequences.** We keep the reach of the web and mature libraries (xterm.js, hls.js, Radix). The interface is the only part written in TypeScript.
