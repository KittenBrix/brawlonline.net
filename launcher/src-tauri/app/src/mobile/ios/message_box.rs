//! iOS: a UIAlertController (gen/apple Alert.swift) with the options' own buttons in their order, so
//! the answer is the index of the one pressed, as `response` is.

use crate::host::message_box::MessageBox;

/// The index of the button pressed, waited for on this thread.
pub fn show(options: &MessageBox, app_name: &str) -> u32 {
    use std::ffi::{c_char, c_void, CString};
    use std::sync::mpsc::Sender;
    extern "C" {
        fn ppo_ios_alert(
            title: *const c_char,
            message: *const c_char,
            buttons: *const c_char,
            cancel_index: i32,
            context: *mut c_void,
            done: extern "C" fn(*mut c_void, i32),
        );
    }
    extern "C" fn pressed(context: *mut c_void, index: i32) {
        // SAFETY: the Box ppo_ios_alert was given, answered once.
        let tx = unsafe { Box::from_raw(context.cast::<Sender<i32>>()) };
        let _ = tx.send(index);
    }
    let text = |s: &str| CString::new(s.replace('\0', "")).unwrap_or_default();
    let title = text(options.title.as_deref().filter(|t| !t.is_empty()).unwrap_or(app_name));
    let message = match (options.message.is_empty(), options.detail.is_empty()) {
        (false, false) => format!("{}\n\n{}", options.message, options.detail),
        (false, true) => options.message.clone(),
        _ => options.detail.clone(),
    };
    let labels: Vec<String> = options.buttons.iter().map(|b| b.replace(['\n', '\r'], " ")).collect();
    let (message, buttons) = (text(&message), text(&labels.join("\n")));
    let (tx, rx) = std::sync::mpsc::channel::<i32>();
    let context = Box::into_raw(Box::new(tx)).cast::<c_void>();
    let cancel = i32::try_from(options.cancel_id).unwrap_or(-1);
    // SAFETY: the texts live through the call; `pressed` takes the context back once.
    unsafe { ppo_ios_alert(title.as_ptr(), message.as_ptr(), buttons.as_ptr(), cancel, context, pressed) };
    rx.recv().ok().and_then(|index| u32::try_from(index).ok()).unwrap_or(options.cancel_id)
}

/// A box that only tells something (the same as android/message_box.rs).
pub fn tell(message: &str, detail: &str) {
    let options = MessageBox {
        kind: "error".into(),
        buttons: Vec::new(),
        default_id: 0,
        cancel_id: 0,
        title: None,
        message: message.to_owned(),
        detail: detail.to_owned(),
    };
    show(&options, "Brawl Online");
}
