// frms PWA service worker — the one allowed JavaScript file (spec §2–3).
// Installing, offline open and (later) notifications only. No app logic.

const CACHE = 'frms-shell-v1';
const SHELL = ['/', '/manifest.json'];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(SHELL)));
  self.skipWaiting();
});

self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  // Never cache API/live traffic — private data stays off the device.
  if (url.pathname.startsWith('/api/')) return;
  if (e.request.method !== 'GET') return;
  // App shell + assets: serve from cache, else fetch and cache, else the shell.
  e.respondWith(
    caches.match(e.request).then((hit) => {
      if (hit) return hit;
      return fetch(e.request)
        .then((res) => {
          const copy = res.clone();
          caches.open(CACHE).then((c) => c.put(e.request, copy));
          return res;
        })
        .catch(() => caches.match('/'));
    })
  );
});
