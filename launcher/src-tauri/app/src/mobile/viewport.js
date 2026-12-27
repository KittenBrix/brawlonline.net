// iOS and Android: the page's scale is its viewport's: laid out `width` CSS pixels wide, at `scale`
// (viewport.rs, with Interface zoom). WKWebView's pageZoom would shrink the page
// without widening its layout. `insets`: the screen's safe-area insets in CSS pixels (top, right,
// bottom, left): the body is padded by them, so no control sits under an iPhone's rounded corners or
// camera cutout, and the body's own background (the theme's colour) fills them.
(function () {
  var width = 980, scale = 1, insets = [0, 0, 0, 0];
  var pad = function () {
    var root = document.documentElement;
    if (!root) return;
    ['top', 'right', 'bottom', 'left'].forEach(function (side, i) {
      root.style.setProperty('--ppo-safe-' + side, insets[i] + 'px');
    });
    if (!document.getElementById('ppo-safe-area')) {
      var style = document.createElement('style');
      style.id = 'ppo-safe-area';
      style.textContent = 'body { box-sizing: border-box; padding: var(--ppo-safe-top) var(--ppo-safe-right) ' +
        'var(--ppo-safe-bottom) var(--ppo-safe-left); }';
      (document.head || root).appendChild(style);
    }
  };
  var set = function () {
    var meta = document.querySelector('meta[name="viewport"]');
    if (!meta) {
      meta = document.createElement('meta');
      meta.name = 'viewport';
      (document.head || document.documentElement).appendChild(meta);
    }
    meta.content = 'width=' + width + ', initial-scale=' + scale + ', minimum-scale=' + scale +
      ', maximum-scale=' + scale + ', user-scalable=no, viewport-fit=cover';
    pad();
  };
  window.__ppoViewport = function (w, s, i) { width = w; scale = s; if (i) insets = i; set(); };
  set();
  document.addEventListener('DOMContentLoaded', set);
})();
