// skins_parts.tsx - the parts of the Skins page that are others in the Android app (README.md beside this file). The
// bundle uses this module for each of upstream's named below; what isn't here is upstream's own.
//
// The app's backend (src-tauri/android) puts skins in costume slots of their own, for offline games alone, and has no
// second Dolphin for live pictures of them. So: no costume to replace, no generated art, no preview; texture packs, stages
// and music are not there; and files come from the app's own picker.
import AddPhotoAlternateOutlinedIcon from "@mui/icons-material/AddPhotoAlternateOutlined";
import RestartAltIcon from "@mui/icons-material/RestartAlt";
import UploadFileOutlinedIcon from "@mui/icons-material/UploadFileOutlined";
import WifiOffIcon from "@mui/icons-material/WifiOff";
import Alert from "@mui/material/Alert";
import Button from "@mui/material/Button";
import CircularProgress from "@mui/material/CircularProgress";
import Dialog from "@mui/material/Dialog";
import DialogActions from "@mui/material/DialogActions";
import DialogContent from "@mui/material/DialogContent";
import Tooltip from "@mui/material/Tooltip";
import type { ComponentProps } from "react";

import * as music from "@/pages/music/music_page";
import * as picker from "@/pages/skins/costume_picker";
import * as art from "@/pages/skins/generate_art";
import * as importing from "@/pages/skins/import_button";
import * as marks from "@/pages/skins/marks";
import * as pictures from "@/pages/skins/picture_menu";
import * as place from "@/pages/skins/place_button";
import { SkinsPageMessages as Messages } from "@/pages/skins/skins_page.messages";
import styles from "@/pages/skins/skins_page.module.css";
import { useSkinsView } from "@/pages/skins/skins_store";
import * as textures from "@/pages/skins/texture_packs";
import * as autoArt from "@/pages/skins/use_auto_art";
import * as viewer from "@/pages/skins/viewer";
import * as stages from "@/pages/stages/stages_page";

import { callApp } from "../electron_shim";

/* eslint-disable import/export -- this file's own win over the star exports' (as in play_page.tsx) */
export * from "@/pages/music/music_page";
export * from "@/pages/skins/costume_picker";
export * from "@/pages/skins/generate_art";
export * from "@/pages/skins/import_button";
export * from "@/pages/skins/marks";
export * from "@/pages/skins/picture_menu";
export * from "@/pages/skins/place_button";
export * from "@/pages/skins/texture_packs";
export * from "@/pages/skins/use_auto_art";
export * from "@/pages/skins/viewer";
export * from "@/pages/stages/stages_page";

/** (iOS has this bundle too, and its page is upstream's.) */
const IOS = window.launcher?.bootstrap?.isIos === true;

const OFFLINE = "Shows in offline games. Online, you play the stock costume.";

/** The files picked in Android's picker, as the page takes them: with the path the app copied each to. */
async function pickFiles(pictures = false): Promise<File[]> {
  const { paths } = (await callApp("android:pickSkinFiles", { pictures })) as { paths: string[] };
  return paths.map((path) => Object.assign(new File([], path.slice(path.lastIndexOf("/") + 1)), { androidPath: path }));
}

export const PlaceButton = (props: ComponentProps<typeof place.PlaceButton>) =>
  IOS ? <place.PlaceButton {...props} /> : null;

export const GenerateArt = (props: ComponentProps<typeof art.GenerateArt>) =>
  IOS ? <art.GenerateArt {...props} /> : null;

export const useAutoArt: typeof autoArt.useAutoArt = (skins, page) => autoArt.useAutoArt(IOS ? skins : NONE, page);
const NONE: Parameters<typeof autoArt.useAutoArt>[0] = [];

export const Viewer = (props: ComponentProps<typeof viewer.Viewer>) =>
  IOS ? <viewer.Viewer {...props} /> : <viewer.Viewer {...props} pick={null} onPreview={undefined} />;

export const clientSideText: typeof marks.clientSideText = (of) => (IOS ? marks.clientSideText(of) : OFFLINE);

export const ClientSideMark = (props: ComponentProps<typeof marks.ClientSideMark>) =>
  IOS ? (
    <marks.ClientSideMark {...props} />
  ) : props.text ? (
    <span className={styles.markLine}>
      <WifiOffIcon />
      {OFFLINE}
    </span>
  ) : (
    <Tooltip title={OFFLINE}>
      <span className={styles.mark} role="img" aria-label={OFFLINE}>
        <WifiOffIcon />
      </span>
    </Tooltip>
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

/** In place of a tab the app doesn't have, where a link or an import can still lead. */
const NotHere = () => (
  <Alert
    severity="info"
    action={
      <Button color="inherit" size="small" onClick={() => useSkinsView.getState().show({ tab: "characters" })}>
        {Messages.back()}
      </Button>
    }
  >
    Only character skins work in the Android app so far, not texture packs, stages or music.
  </Alert>
);

export const TexturePacks = (props: ComponentProps<typeof textures.TexturePacks>) =>
  IOS ? <textures.TexturePacks {...props} /> : <NotHere />;
export const StagesPage = () => (IOS ? <stages.StagesPage /> : <NotHere />);
export const MusicPage = () => (IOS ? <music.MusicPage /> : <NotHere />);
