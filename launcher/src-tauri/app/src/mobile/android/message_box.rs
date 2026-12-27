//! Android: the message box (host/message_box.rs), a dialog over the launcher (Alert.kt).

use super::java::with_alert;
use super::picked::places;
use crate::host::message_box::MessageBox;
use jni::objects::JValue;
use jni::{jni_sig, jni_str};

/// The index of the button pressed, waited for on this thread.
pub fn show(options: &MessageBox, app_name: &str) -> u32 {
    let title = options.title.as_deref().filter(|title| !title.is_empty()).unwrap_or(app_name);
    let message = match (options.message.is_empty(), options.detail.is_empty()) {
        (false, false) => format!("{}\n\n{}", options.message, options.detail),
        (false, true) => options.message.clone(),
        _ => options.detail.clone(),
    };
    let mut labels: Vec<String> = options.buttons.iter().map(|label| label.replace(['\n', '\r'], " ")).collect();
    if labels.is_empty() {
        labels.push("OK".to_owned());
    }
    let places = places(labels.len(), options.cancel_id).map_or(Vec::new(), |places| places.to_vec());
    let cancel = i32::try_from(options.cancel_id).unwrap_or(-1);
    let pressed = with_alert(|env, class| {
        let [title, message, labels] = [env.new_string(title)?, env.new_string(&message)?, env.new_string(labels.join("\n"))?];
        let spots = env.new_int_array(places.len())?;
        spots.set_region(env, 0, &places)?;
        let args = [JValue::from(&title), JValue::from(&message), JValue::from(&labels), JValue::from(&spots), JValue::from(cancel)];
        let signature = jni_sig!((java.lang.String, java.lang.String, java.lang.String, int[], int) -> int);
        env.call_static_method(class, jni_str!("show"), signature, &args)?.i()
    });
    pressed.and_then(|index| u32::try_from(index).ok()).unwrap_or(options.cancel_id)
}

/// A box that only tells something.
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
