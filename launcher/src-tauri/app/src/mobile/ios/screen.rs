//! iOS: the web view's size and the window's safe-area insets, for the page's fit (../viewport.rs).

use crate::mobile::viewport::Insets;
use objc2::msg_send;
use objc2::runtime::AnyObject;
use objc2_foundation::NSRect;
use tauri::WebviewWindow;

/// UIKit's UIEdgeInsets (a view's `safeAreaInsets`).
#[repr(C)]
#[derive(Clone, Copy)]
struct EdgeInsets {
    top: f64,
    left: f64,
    bottom: f64,
    right: f64,
}

// SAFETY: four CGFloats (f64 on every iOS device the app runs on), as UIKit declares it.
unsafe impl objc2::Encode for EdgeInsets {
    const ENCODING: objc2::Encoding =
        objc2::Encoding::Struct("UIEdgeInsets", &[f64::ENCODING, f64::ENCODING, f64::ENCODING, f64::ENCODING]);
}

/// Hands `then` the web view's width, height and insets, in points, on the main thread.
/// The web view's own size: Tauri makes the window the builder's desktop size, so the window and
/// the views down to the web view take the scene's size first.
pub fn measure(window: &WebviewWindow, then: impl FnOnce(f64, f64, Insets) + Send + 'static) {
    let _ = window.with_webview(move |webview| {
        let view = webview.inner() as *mut AnyObject;
        if view.is_null() {
            return;
        }
        // SAFETY: `inner` is the page's WKWebView, used on the main thread (with_webview's).
        let (width, height, insets) = unsafe {
            let ui_window: *mut AnyObject = msg_send![view, window];
            let scene: *mut AnyObject = if ui_window.is_null() { std::ptr::null_mut() } else { msg_send![ui_window, windowScene] };
            if !scene.is_null() {
                let space: *mut AnyObject = msg_send![scene, coordinateSpace];
                let frame: NSRect = msg_send![space, bounds];
                let _: () = msg_send![ui_window, setFrame: frame];
                // UIViewAutoresizingFlexibleWidth | FlexibleHeight.
                let mut v = view;
                while !v.is_null() && v != ui_window {
                    let _: () = msg_send![v, setFrame: frame];
                    let _: () = msg_send![v, setAutoresizingMask: 18usize];
                    v = msg_send![v, superview];
                }
            }
            let bounds: NSRect = msg_send![view, bounds];
            // The window's, as it now is: a turn of the device resizes the window and comes back here.
            let insets: EdgeInsets = if ui_window.is_null() {
                EdgeInsets { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 }
            } else {
                msg_send![ui_window, safeAreaInsets]
            };
            (bounds.size.width, bounds.size.height, insets)
        };
        then(width, height, Insets { top: insets.top, left: insets.left, bottom: insets.bottom, right: insets.right });
    });
}
