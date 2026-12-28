// skins_parts.tsx - the parts of the Skins page that need a Dolphin without a window, without it (README.md in the folder
// above): the live preview and the pictures made in the game. The Tauri Android app has none, even where a Dolphin is
// built in (that one is screens of the app's own). The Tauri apps' bundle uses this module for each of upstream's below;
// on iOS they are upstream's own.
//
// When the app can run one, this file goes (and its line in phone_layout.ts, and skins.css).
import type { ComponentProps } from "react";

import * as art from "@/pages/skins/generate_art";
import * as pictures from "@/pages/skins/picture_menu";
import * as autoArt from "@/pages/skins/use_auto_art";
import * as viewer from "@/pages/skins/viewer";

import { TAURI_ANDROID } from "./tauri_android";

/* eslint-disable import/export -- this file's own win over the star exports' (as in ../play_page.tsx) */
export * from "@/pages/skins/generate_art";
export * from "@/pages/skins/picture_menu";
export * from "@/pages/skins/use_auto_art";
export * from "@/pages/skins/viewer";

const NONE: Parameters<typeof autoArt.useAutoArt>[0] = [];

/** (No skins to make pictures for: else each would be tried, and fail, as the page opens.) */
export const useAutoArt: typeof autoArt.useAutoArt = (skins, page) =>
  autoArt.useAutoArt(TAURI_ANDROID ? NONE : skins, page);

export const GenerateArt = (props: ComponentProps<typeof art.GenerateArt>) =>
  TAURI_ANDROID ? null : <art.GenerateArt {...props} />;

/** The player's own picture can be put in, and taken out again; none is made. */
export const PictureMenu = (props: ComponentProps<typeof pictures.PictureMenu>) => (
  <pictures.PictureMenu {...props} edit={TAURI_ANDROID ? { ...props.edit, onMake: undefined } : props.edit} />
);

/** The stills alone. */
export const Viewer = (props: ComponentProps<typeof viewer.Viewer>) =>
  TAURI_ANDROID ? <viewer.Viewer {...props} pick={null} onPreview={undefined} /> : <viewer.Viewer {...props} />;
