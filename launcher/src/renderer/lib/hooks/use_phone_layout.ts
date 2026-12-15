import useMediaQuery from "@mui/material/useMediaQuery";

/** Narrower than this in the Android app: a phone held upright (about 490 px at its default zoom). */
const PHONE = "(max-width: 759px)";

/**
 * The Android app on a phone held upright: the players rail's buttons go in the chat bar under the page instead of a
 * column of their own, and the pages lay themselves out for the narrow width. Never on the desktop.
 */
export function usePhoneLayout(): boolean {
  const narrow = useMediaQuery(PHONE);
  return window.electron?.bootstrap?.isAndroid === true && narrow;
}
