// Only the public shell is available offline. Never cache API responses.
const shell = ['/', '/remote.css', '/remote.js', '/manifest.webmanifest', '/icon-192.png', '/icon-512.png'];
const cacheName = 'sonara-shell-v1';
self.addEventListener('install', event => {
  event.waitUntil(caches.open(cacheName).then(cache => cache.addAll(shell)));
});
self.addEventListener('fetch', event => {
  const url = new URL(event.request.url);
  if (event.request.method !== 'GET' || url.origin !== location.origin ||
      !shell.includes(url.pathname) || url.search) return;
  event.respondWith(fetch(event.request).catch(async () => (await caches.open(cacheName)).match(url.pathname)));
});
