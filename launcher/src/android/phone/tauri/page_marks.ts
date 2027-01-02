// page_marks.ts - the Tauri Android app's mark on the page, html[data-tauri-android], for phone.css's rules that are
// that app's alone (held sideways, every page scrolls as a whole). In the phone bundles' entries
// (.erb/configs/phone_layout.ts); iOS, which has the same bundle, gets no mark and keeps upstream's layout.
import { TAURI_ANDROID } from "./tauri_android";

if (TAURI_ANDROID) {
  document.documentElement.dataset.tauriAndroid = "";
}
