// skins_parts.tsx - the part of the Skins page that needs a Dolphin without a window, without it (README.md in the folder
// above): the live preview. The Tauri Android app has none, even where a Dolphin is built in (that one is screens of the
// app's own). The Tauri apps' bundle uses this module for upstream's viewer; on iOS it is upstream's own. The pictures of
// skins (Auto generate) are upstream's everywhere: the launcher draws them from the skin's file, no game needed.
//
// When the app can run one, this file goes (and its line in phone_layout.ts, and skins.css).
import type { ComponentProps } from "react";

import * as viewer from "@/pages/skins/viewer";

import { TAURI_ANDROID } from "./tauri_android";

/* eslint-disable import/export -- this file's own win over the star export's (as in ../play_page.tsx) */
export * from "@/pages/skins/viewer";

/** The stills alone. */
export const Viewer = (props: ComponentProps<typeof viewer.Viewer>) =>
  TAURI_ANDROID ? <viewer.Viewer {...props} pick={null} onPreview={undefined} /> : <viewer.Viewer {...props} />;
