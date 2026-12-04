/* Entry point: exposes the store to templates as A and starts the app.
   Runs after Voodoo.js loads and before it walks the page. */
(function () {
  'use strict';
  document.addEventListener('DOMContentLoaded', function () {
    if (!window.V) return;
    window.VK.start();
    window.V.config.globals.A = window.VK.app;
  });
})();
