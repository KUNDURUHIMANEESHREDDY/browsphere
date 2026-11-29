/* Native titlebar controls for the undecorated Tauri 2 window.
   Never simulate closing/minimizing a desktop window in the web preview. */
(function (root, factory) {
  'use strict';
  var api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  if (!root || !root.document) return;
  if (root.document.readyState === 'loading') {
    root.document.addEventListener('DOMContentLoaded', function () {
      api.bind(root.document, root);
    }, { once: true });
  } else {
    api.bind(root.document, root);
  }
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';
  var METHODS = Object.freeze({
    close: 'close',
    minimize: 'minimize',
    maximize: 'toggleMaximize'
  });

  function nativeWindow(root) {
    // Coordinate the main window with Lucia's companion using native commands.
    var core = root && root.__TAURI__ && root.__TAURI__.core;
    if (core && typeof core.invoke === 'function') {
      return {
        close: function () { return core.invoke('window_close'); },
        minimize: function () { return core.invoke('window_minimize'); },
        toggleMaximize: function () { return core.invoke('window_toggle_maximize'); }
      };
    }
    var getter = root && root.__TAURI__ && root.__TAURI__.window &&
      root.__TAURI__.window.getCurrentWindow;
    if (typeof getter !== 'function') return null;
    try { return getter(); } catch (_) { return null; }
  }

  async function perform(win, action) {
    var method = METHODS[action];
    if (!method || !win || typeof win[method] !== 'function') return false;
    await win[method]();
    return true;
  }

  function reportError(doc, root, action, error) {
    var hud = doc.getElementById('hudToast');
    if (hud) {
      hud.textContent = 'Unable to ' + action + ' window';
      hud.classList.remove('opacity-0');
      if (typeof root.setTimeout === 'function') {
        root.setTimeout(function () { hud.classList.add('opacity-0'); }, 2500);
      }
    }
    if (root.console && typeof root.console.error === 'function') {
      root.console.error('Browsphere window control failed:', error);
    }
  }

  function bind(doc, root) {
    var win = nativeWindow(root);
    Array.prototype.forEach.call(doc.querySelectorAll('[data-window-action]'), function (btn) {
      var action = btn.getAttribute('data-window-action');
      if (!METHODS[action] || !win || typeof win[METHODS[action]] !== 'function') {
        btn.disabled = true;
        btn.title = (btn.title || action) + ' (desktop app only)';
        return;
      }
      btn.addEventListener('click', function (event) {
        event.preventDefault();
        perform(win, action).catch(function (error) {
          reportError(doc, root, action, error);
        });
      });
    });
  }
  return { nativeWindow: nativeWindow, perform: perform, bind: bind };
});
