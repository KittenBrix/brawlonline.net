//! iOS and Android: the page's scale and its room at the screen's edges, given to viewport.js from the
//! web view's size and insets, which each system measures (`screen`).

use tauri::WebviewWindow;

/// The screen's unsafe edges, in the web view's own points.
#[derive(Clone, Copy, Default)]
pub struct Insets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

/// The page's scale, `factor` (Interface zoom) times its fit. As the Android app's viewport
/// does (launcher/src/android/viewport.ts), the page is 720 CSS pixels tall at the web view's
/// shape, and the desktop window's narrowest width (MIN_WINDOW, 980) when it is taller than wide.
/// WKWebView's `pageZoom` shrinks a page without widening its layout, so the scale is the
/// viewport's (viewport.js): `width` the web view's width over the scale, and that scale.
/// The page keeps its controls out of the screen's unsafe edges (an iPhone's rounded corners, its
/// camera cutout, the home bar), where one in a corner, Settings say, was cut off by the curve and
/// could not be tapped: viewport.js pads the page's body by the window's safe-area insets, so the
/// body's own background (the theme's colour) fills them.
/// On a phone the page is also 12.5 % bigger than its fit before Interface zoom: at the fit alone
/// (720 CSS pixels in a phone's 390 or so points) its smallest controls were too small to tap.
pub fn zoom(window: &WebviewWindow, factor: f64) {
    let page = window.clone();
    super::screen::measure(window, move |width, height, insets| {
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        // The page's fit is to the safe area, which its controls are kept in.
        let (safe_w, safe_h) = ((width - insets.left - insets.right).max(1.0), (height - insets.top - insets.bottom).max(1.0));
        let fit = if height > width { safe_w / crate::interface_zoom::MIN_WINDOW.width } else { safe_h / 720.0 };
        // A phone (its short side under 500 points; an iPad mini's is 744): a little bigger.
        let phone = if width.min(height) < 500.0 { 1.125 } else { 1.0 };
        let scale = factor * fit * phone;
        let _ = page.eval(format!(
            "window.__ppoViewport && window.__ppoViewport({:.2}, {scale:.4}, [{:.2}, {:.2}, {:.2}, {:.2}])",
            width / scale,
            insets.top / scale,
            insets.right / scale,
            insets.bottom / scale,
            insets.left / scale,
        ));
    });
}
