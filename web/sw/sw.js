// LarOS service worker. Built by vite.config.ts (`pwaServiceWorker`), which replaces
// __BUILD__ with a value that changes on every build, so each new version of the interface
// is a new worker and the page can offer to reload.
//
// - Pages: network first, the last good page when offline (the shell then shows that the
//   server cannot be reached).
// - /assets/*: hashed file names never change, so cache first; old ones are pruned.
// - Icons, wallpapers, fonts, manifest: served from cache and refreshed in the background.
// - /api/* and anything not GET: never touched.
const BUILD = "__BUILD__";
const PAGES = `laros-pages-${BUILD}`;
const ASSETS = "laros-assets";
const STATIC = `laros-static-${BUILD}`;
const MAX_ASSETS = 300;

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(PAGES).then((cache) => cache.add("/")).catch(() => undefined));
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const keep = new Set([PAGES, ASSETS, STATIC]);
      for (const name of await caches.keys()) if (!keep.has(name)) await caches.delete(name);
      await pruneAssets();
      await self.clients.claim();
    })(),
  );
});

self.addEventListener("message", (event) => {
  if (event.data === "skipWaiting") self.skipWaiting();
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  if (request.method !== "GET") return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin || url.pathname.startsWith("/api/")) return;
  if (request.mode === "navigate") event.respondWith(page(request));
  else if (url.pathname.startsWith("/assets/")) event.respondWith(cacheFirst(request));
  else event.respondWith(staleWhileRevalidate(request));
});

async function page(request) {
  const cache = await caches.open(PAGES);
  try {
    const response = await fetch(request);
    if (response.ok) await cache.put("/", response.clone());
    return response;
  } catch (error) {
    const cached = await cache.match("/");
    if (cached) return cached;
    throw error;
  }
}

async function cacheFirst(request) {
  const cache = await caches.open(ASSETS);
  const cached = await cache.match(request);
  if (cached) return cached;
  const response = await fetch(request);
  if (response.ok) await cache.put(request, response.clone());
  return response;
}

async function staleWhileRevalidate(request) {
  const cache = await caches.open(STATIC);
  const cached = await cache.match(request);
  const fresh = fetch(request)
    .then(async (response) => {
      if (response.ok) await cache.put(request, response.clone());
      return response;
    })
    .catch(() => cached);
  return cached ?? fresh;
}

/** Keeps the asset cache bounded: the oldest entries go first. */
async function pruneAssets() {
  const cache = await caches.open(ASSETS);
  const keys = await cache.keys();
  for (const key of keys.slice(0, Math.max(0, keys.length - MAX_ASSETS))) await cache.delete(key);
}
