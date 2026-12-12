import { useCallback, useLayoutEffect, useRef } from "react";

type Box = Pick<DOMRect, "left" | "top" | "width" | "height">;
type Flight = { frame: HTMLElement; from: Box; opacity: number; kind: "place" | "minimize" | "restore" };
const running = new WeakMap<HTMLElement, Animation>();

/** A pointer gesture must never compete with a previous placement. */
export function stopFlight(frame: HTMLElement) {
  running.get(frame)?.cancel();
  running.delete(frame);
}

/** Use the icon's resting position even while the whole Dock is sliding off screen. */
function dockTarget(id: string, frame: HTMLElement): Box {
  const icon = document.querySelector<HTMLElement>(`[data-dock-app="${CSS.escape(id)}"]`);
  const dock = icon?.closest("[data-dock]");
  const track = dock?.parentElement?.getBoundingClientRect();
  if (!icon || !dock || !track) {
    return { left: innerWidth / 2, top: innerHeight, width: 1, height: 1 };
  }
  const rect = icon.getBoundingClientRect();
  const bar = dock.getBoundingClientRect();
  const x = Math.max(bar.left, Math.min(bar.right, rect.left + rect.width / 2));
  const y = track.top + rect.top - bar.top + rect.height / 2;
  const width = Math.min(rect.width, rect.height * frame.offsetWidth / frame.offsetHeight);
  const height = width * frame.offsetHeight / frame.offsetWidth;
  return { left: x - width / 2, top: y - height / 2, width, height };
}

/** The layout already has its final size. Move its centre and scale the painted layer only. */
function fit(box: Box, layout: Box) {
  const x = box.left - layout.left + (box.width - layout.width) / 2;
  const y = box.top - layout.top + (box.height - layout.height) / 2;
  return `translate(${x}px, ${y}px) scale(${box.width / layout.width}, ${box.height / layout.height})`;
}

function play(id: string, { frame, from, opacity, kind }: Flight, settle: (id: string) => void) {
  if (!frame.isConnected || frame.hidden || frame.dataset.leaving === "close") return;
  const minimizing = kind === "minimize";
  if (minimizing !== (frame.dataset.leaving === "minimize")) return;
  const style = getComputedStyle(frame);
  // Production CSS can shorten 380ms to .38s. The Web Animations API always takes milliseconds.
  const token = style.getPropertyValue(minimizing ? "--duration-slow" : "--duration-base").trim();
  const duration = parseFloat(token) * (token.endsWith("ms") ? 1 : 1000);
  if (!duration || !frame.animate) {
    if (minimizing) settle(id);
    return;
  }
  // Unhiding restarts the ordinary open animation. It must not affect the destination measurement.
  for (const animation of frame.getAnimations()) {
    if (animation instanceof CSSAnimation) animation.cancel();
  }
  const layout = frame.getBoundingClientRect();
  if (!layout.width || !layout.height) return;
  const dock = kind === "place" ? null : dockTarget(id, frame);
  const start = kind === "restore" && dock ? dock : from;
  const end = minimizing && dock ? dock : layout;
  const easing = style.getPropertyValue(minimizing ? "--ease-in-out" : "--ease-out").trim();
  const animation = frame.animate([
    { transform: fit(start, layout), opacity: kind === "restore" ? 0 : opacity },
    { transform: fit(end, layout), opacity: minimizing ? 0 : 1 },
  ], { duration, easing, fill: minimizing ? "forwards" : "none" });
  animation.id = `window-${kind}`;
  running.set(frame, animation);
  animation.onfinish = () => {
    if (running.get(frame) !== animation) return;
    if (minimizing) settle(id);
    else running.delete(frame);
  };
}

/** Capture before changing geometry, then start after React commits and before the next paint. */
export function useFrameMotion(settle: (id: string) => void) {
  const pending = useRef(new Map<string, Flight>());
  useLayoutEffect(() => {
    for (const [id, flight] of pending.current) play(id, flight, settle);
    pending.current.clear();
  });
  return useCallback((id: string, kind: Flight["kind"] | "close") => {
    if (typeof CSS === "undefined" || !CSS.escape) return;
    const frame = document.querySelector<HTMLElement>(`[data-window="${CSS.escape(id)}"]`);
    if (!frame || (kind === "restore" && !frame.hidden && !frame.dataset.leaving)) return;
    const from = frame.getBoundingClientRect();
    const opacity = running.has(frame) ? Number(getComputedStyle(frame).opacity) : 1;
    stopFlight(frame);
    if (kind === "close") pending.current.delete(id);
    else pending.current.set(id, { frame, from, opacity, kind: kind === "restore" && !frame.hidden ? "place" : kind });
  }, []);
}
