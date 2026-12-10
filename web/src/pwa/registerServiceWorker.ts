// Registers sw.js (built only in production) and reports when a new version is waiting.
import { noteUpdate } from "./pwaStore";

export function registerServiceWorker(): void {
  // No worker in development or in the mock build: they have no real server behind them.
  if (import.meta.env.DEV || import.meta.env.VITE_MOCK === "1" || !("serviceWorker" in navigator)) return;
  const sw = navigator.serviceWorker;
  let reloading = false;
  sw.addEventListener("controllerchange", () => {
    if (reloading) return;
    reloading = true;
    location.reload();
  });
  window.addEventListener("load", () => {
    sw.register("/sw.js").then(
      (registration) => {
        const watch = (worker: ServiceWorker | null) => {
          worker?.addEventListener("statechange", () => {
            // A waiting worker with a page already controlled = an update, not the first install.
            if (worker.state === "installed" && sw.controller) noteUpdate(worker);
          });
        };
        if (registration.waiting && sw.controller) noteUpdate(registration.waiting);
        registration.addEventListener("updatefound", () => watch(registration.installing));
        // Check again every hour while the app stays open.
        setInterval(() => void registration.update().catch(() => undefined), 3_600_000);
      },
      () => undefined, // offline support is a bonus; the app works without it
    );
  });
}
