import type { BrawlbackState } from "../dolphin/brawlback/types";

/** Brawlback is a desktop Dolphin: not on a phone (Settings hides it; Home asks for its state). */
export const NO_BRAWLBACK: BrawlbackState = {
  status: "unsupported",
  folder: "",
  account: null,
  dolphin: { installed: null, latest: null },
  cardReady: false,
  cardBytes: 0,
  disc: { status: "none", md5: null },
  job: null,
  enabled: false,
  connection: "off",
  online: null,
  queue: "idle",
  match: null,
  rooms: null,
  room: null,
  error: null,
};
