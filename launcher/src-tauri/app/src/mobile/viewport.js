// iOS: the page's scale is its viewport's: laid out `width` CSS pixels wide, at `scale`
// (window.rs mobile_zoom, with Interface zoom). WKWebView's pageZoom would shrink the page
// without widening its layout.
(function () {
  var width = 980, scale = 1;
  var set = function () {
    var meta = document.querySelector('meta[name="viewport"]');
    if (!meta) {
      meta = document.createElement('meta');
      meta.name = 'viewport';
      (document.head || document.documentElement).appendChild(meta);
    }
    meta.content = 'width=' + width + ', initial-scale=' + scale + ', minimum-scale=' + scale +
      ', maximum-scale=' + scale + ', user-scalable=no, viewport-fit=cover';
  };
  window.__ppoViewport = function (w, s) { width = w; scale = s; set(); };
  set();
  document.addEventListener('DOMContentLoaded', set);
})();
