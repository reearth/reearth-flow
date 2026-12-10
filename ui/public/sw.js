/* global self, caches */
// Replaces the tile-signing service worker that earlier versions registered at
// this path: browsers fetch this update, then it clears that worker's caches and
// unregisters itself. Nothing else in the app uses a service worker or caches.
self.addEventListener("install", () => {
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    (async () => {
      const names = await caches.keys();
      await Promise.all(names.map((name) => caches.delete(name)));
      await self.registration.unregister();
    })(),
  );
});
