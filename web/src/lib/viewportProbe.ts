// A small on-screen readout of the viewport sizes, for chasing layout bands on a real device
// (iOS home-screen apps can't open developer tools). Off unless the address has
// `?debug=viewport` once (remembered on the device) and gone after `?debug=off`. The labels are
// CSS and DOM names a developer looks up, not interface text, so they stay untranslated.

const KEY = "lar.debug.viewport";

/** CSS lengths measured with a hidden probe, by the name shown in the readout. */
const LENGTHS = ["100%", "100vh", "100lvh", "100dvh", "100svh", "env(safe-area-inset-top)", "env(safe-area-inset-bottom)", "var(--screen-gap, 0px)", "var(--screen-bottom)"];

/** Turns the readout on or off from the address (`?debug=viewport` / `?debug=off`) and says whether it is on. */
export function viewportProbeEnabled(search: string, storage: Pick<Storage, "getItem" | "setItem" | "removeItem">): boolean {
  const debug = new URLSearchParams(search).get("debug");
  if (debug === "viewport") storage.setItem(KEY, "1");
  if (debug === "off") storage.removeItem(KEY);
  return storage.getItem(KEY) === "1";
}

/** Measures one CSS length as a fixed element's height (or its bottom offset for `--screen-bottom`). */
function measure(doc: Document, length: string): number {
  const el = doc.createElement("div");
  el.style.cssText = "position:fixed;top:0;left:0;width:0;visibility:hidden;pointer-events:none";
  el.style.height = length.startsWith("var(") ? `calc(0px - ${length})` : length;
  doc.body.append(el);
  const height = el.getBoundingClientRect().height;
  el.remove();
  return Math.round(height);
}

/** The readout lines for the current state of the window. */
export function viewportReport(win: Window): string[] {
  const vv = win.visualViewport;
  const mode = ["fullscreen", "standalone", "minimal-ui", "browser"].find((m) => win.matchMedia(`(display-mode: ${m})`).matches) ?? "?";
  return [
    `mode ${mode} · ${win.document.visibilityState}`,
    `screen ${win.screen.width}×${win.screen.height} · dpr ${win.devicePixelRatio}`,
    `inner ${win.innerWidth}×${win.innerHeight}`,
    `visual ${Math.round(vv?.width ?? 0)}×${Math.round(vv?.height ?? 0)} @${Math.round(vv?.offsetTop ?? 0)} ×${(vv?.scale ?? 1).toFixed(2)}`,
    `client ${win.document.documentElement.clientHeight} · scroll ${win.scrollY} · standalone ${String((win.navigator as { standalone?: boolean }).standalone)}`,
    `orientation ${win.screen.orientation?.type ?? "?"}`,
    ...LENGTHS.map((length) => `${length} ${measure(win.document, length)}`),
  ];
}

/** Shows the readout in a corner and keeps it current. Returns a function that removes it. */
export function showViewportProbe(win: Window = window): () => void {
  const doc = win.document;
  const box = doc.createElement("pre");
  box.setAttribute("aria-hidden", "true");
  box.style.cssText =
    "position:fixed;left:8px;bottom:calc(var(--safe-bottom) + 8px);z-index:2147483647;margin:0;padding:6px 8px;" +
    "font:11px/1.35 ui-monospace,monospace;color:#fff;background:rgb(0 0 0 / 0.7);border-radius:8px;pointer-events:none;white-space:pre";
  doc.body.append(box);
  // A log of the last changes, newest first, so a short-lived state after resuming stays visible.
  const history: string[] = [];
  const render = () => {
    box.textContent = [...viewportReport(win), "—", ...history].join("\n");
  };
  const update = (event: string) => {
    history.unshift(`${new Date().toTimeString().slice(0, 8)} ${event} inner ${win.innerHeight} lvh ${measure(doc, "100lvh")}`);
    history.length = Math.min(history.length, 6);
    render();
  };
  const events = ["resize", "orientationchange", "pageshow", "focus"] as const;
  const listeners = events.map((name) => [name, () => update(name)] as const);
  for (const [name, fn] of listeners) win.addEventListener(name, fn);
  const visible = () => update("visibility");
  doc.addEventListener("visibilitychange", visible);
  const timer = win.setInterval(render, 2000);
  update("start");
  return () => {
    for (const [name, fn] of listeners) win.removeEventListener(name, fn);
    doc.removeEventListener("visibilitychange", visible);
    win.clearInterval(timer);
    box.remove();
  };
}
