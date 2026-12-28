// skins_parts.tsx - the parts of the Skins page that are others in the Android app (README.md beside this file). The
// bundle uses this module for each of upstream's named below; what isn't here is upstream's own.
//
// The app's backend (src-tauri/android) puts skins in costume slots of their own, for offline games alone, and makes no
// pictures in the game. So: no costume to replace, no generated art, and other words on what shows online; files come
// from the app's own picker; and the live preview runs only while the page is on screen. Stages, music and texture packs
// are the desktop's.
import AddPhotoAlternateOutlinedIcon from "@mui/icons-material/AddPhotoAlternateOutlined";
import RestartAltIcon from "@mui/icons-material/RestartAlt";
import UploadFileOutlinedIcon from "@mui/icons-material/UploadFileOutlined";
import WifiOffIcon from "@mui/icons-material/WifiOff";
import Button from "@mui/material/Button";
import CircularProgress from "@mui/material/CircularProgress";
import Dialog from "@mui/material/Dialog";
import DialogActions from "@mui/material/DialogActions";
import DialogContent from "@mui/material/DialogContent";
import Tooltip from "@mui/material/Tooltip";
import { type ComponentProps, useEffect, useState } from "react";

import * as picker from "@/pages/skins/costume_picker";
import * as art from "@/pages/skins/generate_art";
import * as importing from "@/pages/skins/import_button";
import * as marks from "@/pages/skins/marks";
import * as pictures from "@/pages/skins/picture_menu";
import * as place from "@/pages/skins/place_button";
import { SkinsPageMessages as Messages } from "@/pages/skins/skins_page.messages";
import styles from "@/pages/skins/skins_page.module.css";
import { useSkinsView } from "@/pages/skins/skins_store";
import * as autoArt from "@/pages/skins/use_auto_art";
import * as viewer from "@/pages/skins/viewer";

import { callApp } from "../electron_shim";

/* eslint-disable import/export -- this file's own win over the star exports' (as in play_page.tsx) */
export * from "@/pages/skins/costume_picker";
export * from "@/pages/skins/generate_art";
export * from "@/pages/skins/import_button";
export * from "@/pages/skins/marks";
export * from "@/pages/skins/picture_menu";
export * from "@/pages/skins/place_button";
export * from "@/pages/skins/use_auto_art";
export * from "@/pages/skins/viewer";

/** (iOS has this bundle too, and its page is upstream's.) */
const IOS = window.launcher?.bootstrap?.isTauriMobile === true; // the Tauri apps (iOS, Tauri Android)

const OFFLINE = "Shows in offline games. Online, you play the stock costume.";

/** The files picked in Android's picker, as the page takes them: with the path the app copied each to. */
export async function pickFiles(pictures = false): Promise<File[]> {
  const { paths } = (await callApp("android:pickSkinFiles", { pictures })) as {
    paths: string[];
  };
  return paths.map((path) =>
    Object.assign(new File([], path.slice(path.lastIndexOf("/") + 1)), {
      androidPath: path,
    }),
  );
}

export const PlaceButton = (props: ComponentProps<typeof place.PlaceButton>) =>
  IOS ? <place.PlaceButton {...props} /> : null;

export const GenerateArt = (props: ComponentProps<typeof art.GenerateArt>) =>
  IOS ? <art.GenerateArt {...props} /> : null;

export const useAutoArt: typeof autoArt.useAutoArt = (skins, page) => autoArt.useAutoArt(IOS ? skins : NONE, page);
const NONE: Parameters<typeof autoArt.useAutoArt>[0] = [];

/** Whether the page is on screen: not behind a game, another app or a locked phone. */
const useOnScreen = () => {
  const [on, setOn] = useState(!document.hidden);
  useEffect(() => {
    const look = () => setOn(!document.hidden);
    document.addEventListener("visibilitychange", look);
    return () => document.removeEventListener("visibilitychange", look);
  }, []);
  return on;
};

/** (Without a pick the preview's Dolphin closes; back on screen, the same pick starts it again.) */
export const Viewer = (props: ComponentProps<typeof viewer.Viewer>) => {
  const onScreen = useOnScreen();
  return <viewer.Viewer {...props} pick={IOS || onScreen ? props.pick : null} />;
};

const mark = (label: string, text?: boolean, tone = "") =>
  text ? (
    <span className={`${styles.markLine} ${tone}`}>
      <WifiOffIcon />
      {label}
    </span>
  ) : (
    <Tooltip title={label}>
      <span className={`${styles.mark} ${tone}`} role="img" aria-label={label}>
        <WifiOffIcon />
      </span>
    </Tooltip>
  );

/** (Stages and music are as on the desktop: only this player sees and hears them.) */
export const clientSideText: typeof marks.clientSideText = (of = "skins") =>
  IOS || of !== "skins" ? marks.clientSideText(of) : OFFLINE;

export const ClientSideMark = (props: ComponentProps<typeof marks.ClientSideMark>) =>
  IOS || (props.of ?? "skins") !== "skins" ? <marks.ClientSideMark {...props} /> : mark(OFFLINE, props.text);

/** The app has no game that is only offline (the desktop's Training Mode): such a stage shows in none. */
const NO_GAME = "Plays differently from the game's own stage, so the app leaves it out.";

export const OfflineMark = (props: ComponentProps<typeof marks.OfflineMark>) => {
  const stages = useSkinsView((s) => s.tab === "stages");
  return IOS || !stages ? <marks.OfflineMark {...props} /> : mark(NO_GAME, props.text, styles.warn);
};

export const CheckedMark = (props: ComponentProps<typeof marks.CheckedMark>) =>
  props.checked === "offline" ? (
    <OfflineMark text={props.text} testId="listing-offline" />
  ) : (
    <marks.CheckedMark {...props} />
  );

/** (No menu: Android's picker has no folders.) */
export const ImportButton = (props: ComponentProps<typeof importing.ImportButton>) =>
  IOS ? (
    <importing.ImportButton {...props} />
  ) : (
    <Button
      size="small"
      variant="outlined"
      className={styles.headButton}
      startIcon={props.busy ? <CircularProgress size={16} /> : <UploadFileOutlinedIcon />}
      disabled={props.busy}
      onClick={() => void pickFiles().then((files) => files.length > 0 && props.onFiles(files))}
      data-testid="skins-import"
    >
      {Messages.import()}
    </Button>
  );

/** A picture of the player's own in place of the skin's, or the skin's again. */
export const PictureMenu = (props: ComponentProps<typeof pictures.PictureMenu>) => {
  const { kind, picture, edit } = props;
  if (IOS || edit.making.includes(kind)) {
    return <pictures.PictureMenu {...props} />;
  }
  const label = picture.custom ? Messages.resetToDefault() : Messages.uploadOwn();
  return (
    <button
      type="button"
      className={styles.pictureEdit}
      aria-label={label}
      onClick={() =>
        picture.custom
          ? edit.onReset(kind)
          : void pickFiles(true).then(([file]) => file !== undefined && edit.onUpload(kind, file))
      }
      data-testid={`skin-${kind}-edit`}
    >
      {picture.custom ? <RestartAltIcon /> : <AddPhotoAlternateOutlinedIcon />}
    </button>
  );
};

/** The page opens this when a fighter has no slot left: the desktop offers a costume's place. */
export const CostumePicker = (props: ComponentProps<typeof picker.CostumePicker>) =>
  IOS ? (
    <picker.CostumePicker {...props} />
  ) : (
    <Dialog open={true} onClose={props.onClose} data-testid="no-slot-left">
      <DialogContent>This fighter has no costume slot left. Turn off another of their skins first.</DialogContent>
      <DialogActions>
        <Button onClick={props.onClose}>OK</Button>
      </DialogActions>
    </Dialog>
  );
