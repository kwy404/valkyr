/* Runs before first paint: applies the saved or requested theme so the page
   never flashes the wrong colors. */
(function () {
  'use strict';
  var theme = '';
  var m = /[?&]theme=(dark|light)/.exec(window.location.search);
  if (m) theme = m[1];
  if (!theme) { try { theme = window.localStorage.getItem('vk.theme') || ''; } catch (e) { /* storage off */ } }
  if (theme !== 'dark' && theme !== 'light') theme = window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  document.documentElement.setAttribute('data-theme', theme);
})();
