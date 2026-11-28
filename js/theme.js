// Day / Night mode. A classic (non-module) script loaded in <head> so the
// right colours apply before the first paint. Each device keeps its own
// choice: 'auto' (follow the system), 'day' or 'night'.
(function () {
  var KEY = 'couchlink-theme';
  var root = document.documentElement;
  var media = window.matchMedia ? matchMedia('(prefers-color-scheme: dark)') : null;
  var listeners = [];

  function pref() {
    try { return localStorage.getItem(KEY) || 'auto'; } catch (e) { return 'auto'; }
  }
  function resolved(p) {
    if (p === 'day' || p === 'night') return p;
    return media && media.matches ? 'night' : 'day';
  }
  function apply() {
    var t = resolved(pref());
    root.dataset.theme = t;
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.content = t === 'night' ? '#141414' : (document.body && document.body.classList.contains('phone') ? '#FFFFFF' : '#F4F2EE');
    listeners.forEach(function (fn) { fn(t); });
  }

  window.couchlinkTheme = {
    /** 'day' or 'night', as currently shown. */
    get: function () { return resolved(pref()); },
    /** 'auto', 'day' or 'night', as chosen. */
    pref: pref,
    set: function (p) {
      try { if (p === 'auto') localStorage.removeItem(KEY); else localStorage.setItem(KEY, p); } catch (e) { /* private mode */ }
      apply();
    },
    /** Switches to the other mode. */
    toggle: function () { this.set(resolved(pref()) === 'night' ? 'day' : 'night'); },
    onChange: function (fn) { listeners.push(fn); },
  };

  // Any element with data-theme-toggle switches modes and shows the mode
  // it switches to (☀ in night mode, ☾ in day mode).
  function paintButtons(t) {
    var els = document.querySelectorAll('[data-theme-toggle]');
    for (var i = 0; i < els.length; i++) {
      var icon = t === 'night' ? '☀' : '☾';
      // Only write on change: writing always fires the observer below.
      if (els[i].textContent !== icon) els[i].textContent = icon;
      if (els[i].title !== (t === 'night' ? 'Day mode' : 'Night mode')) els[i].title = t === 'night' ? 'Day mode' : 'Night mode';
    }
  }
  listeners.push(paintButtons);
  document.addEventListener('click', function (e) {
    var b = e.target.closest && e.target.closest('[data-theme-toggle]');
    if (b) window.couchlinkTheme.toggle();
  });
  new MutationObserver(function () { paintButtons(resolved(pref())); })
    .observe(root, { childList: true, subtree: true });

  if (media && media.addEventListener) media.addEventListener('change', apply);
  window.addEventListener('storage', function (e) { if (e.key === KEY) apply(); });
  apply();
  document.addEventListener('DOMContentLoaded', apply);
})();
