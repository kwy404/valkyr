/* Runs before first paint: applies the saved or requested theme so the page
   never flashes the wrong colors. */
function VK_applyScheme(theme) {
  var html = document.documentElement;
  html.setAttribute('data-theme', theme);
  html.style.colorScheme = 'only ' + theme;
  var meta = document.getElementById('vk-scheme') || document.querySelector('meta[name="color-scheme"]');
  if (meta) meta.setAttribute('content', 'only ' + theme);
}
(function () {
  'use strict';
  var theme = '';
  var m = /[?&]theme=(dark|light)/.exec(window.location.search);
  if (m) theme = m[1];
  if (!theme) { try { theme = window.localStorage.getItem('vk.theme') || ''; } catch (e) { /* storage off */ } }
  if (theme !== 'dark' && theme !== 'light') theme = window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  // 'only' stops forced dark modes (Opera GX, Chromium auto dark) from repainting the page.
  VK_applyScheme(theme);
})();
