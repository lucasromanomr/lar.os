// LarOS behaves like an installed app: no page zoom. The viewport tag asks for that, but iOS
// ignores `user-scalable=no`, so pinch gestures and Ctrl+wheel (trackpad pinch) are stopped
// here. Elements marked `data-allow-zoom` (an image viewer) keep their own gestures.

function allowed(target: EventTarget | null): boolean {
  return target instanceof Element && target.closest("[data-allow-zoom]") !== null;
}

export function zoomBlocker(event: Event): void {
  if (allowed(event.target)) return;
  if (event.type === "wheel" && !(event as WheelEvent).ctrlKey) return;
  if (event.type === "touchmove" && (event as TouchEvent).touches.length < 2) return;
  event.preventDefault();
}

export function blockZoom(win: Window = window): () => void {
  const types = ["gesturestart", "gesturechange", "gestureend", "touchmove", "wheel"];
  for (const type of types) win.document.addEventListener(type, zoomBlocker, { passive: false });
  return () => {
    for (const type of types) win.document.removeEventListener(type, zoomBlocker);
  };
}
