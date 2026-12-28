// use_emissary.ts - EmissaryRecomp's download in the Tauri Android app, for upstream's popup, its Settings > Add-ons card
// and the sidebar's update: from the app's client store (window.launcher.engines), which Settings > Game client uses too.
// Upstream's own downloader is off there (mobile/engines.rs), so its Download could only answer "Could not reach
// GitHub". Upstream's state stays what everything reads; what the store knows is put over it (`withStore`).
import type { EmissaryState } from "@dolphin/emissary/types";
import log from "electron-log";
import type { EngineDownload, EngineOffer, EnginesState } from "engines/ipc";

import * as upstream from "@/lib/emissary/use_emissary";

import { compareVersions } from "../shared/compare_versions";
import { TAURI_ANDROID } from "./tauri_android";

// Everything else that module exports, as it is (a module's own export wins over a star export).
/* eslint-disable import/export */
export * from "@/lib/emissary/use_emissary";

const CLIENT = "emissary";
/** How often a download's progress is asked for. */
const LOOK_MS = 500;
/** What a pack takes unpacked, for one byte of its download (v0.7.40: 81 MB, 250 MB). The game plays the disc image in place. */
const UNPACKED = 3;

/** Upstream's state, without the store's part. */
let base: EmissaryState | null = null;
/** What is shown: `base` with it. */
let shown: EmissaryState | null = null;
let store: EnginesState | null = null;
let download: EngineDownload | null = null;
/** Why the last download ended without a version. */
let error: string | null = null;
/** Why the versions to download aren't known. */
let lookupError: string | null = null;
/** A download of this page is under way. */
let busy = false;
let watching = false;

const messageOf = (err: unknown) => (err instanceof Error ? err.message : String(err));

/** The newest version there is to download, one that can play online before one that can't. */
const newestOffer = (state: EnginesState | null): EngineOffer | null => {
  const offers = (state?.offers ?? [])
    .filter((offer) => offer.backend === CLIENT && !offer.preview)
    .sort((a, b) => compareVersions(b.version, a.version));
  return offers.find((offer) => !offer.offlineOnly) ?? offers[0] ?? null;
};

/** The offer that updates the version in use: not one that the player keeps, previews or added. */
const updateOffer = (state: EnginesState | null): EngineOffer | null => {
  const used = state?.versions.find((version) => version.backend === CLIENT && version.selected);
  const offer = newestOffer(state);
  if (!used || !offer || used.pinned || used.preview || used.sideloaded) {
    return null;
  }
  return compareVersions(offer.version, used.version) > 0 ? offer : null;
};

const releaseOf = (offer: EngineOffer): NonNullable<EmissaryState["latest"]> => ({
  version: `v${offer.version}`,
  assetName: "",
  url: "",
  size: offer.bytes,
  sha256: null,
  manifestUrl: null,
  manifest: null,
});

const withStore = (state: EmissaryState | null): EmissaryState | null => {
  if (!state || !store || store.linked) {
    return state;
  }
  if (download) {
    const downloading = download.phase === "downloading";
    return {
      ...state,
      status: "downloading",
      error: null,
      job: {
        kind: state.installed ? "update" : "install",
        phase: downloading ? "download" : "unpack",
        current: downloading ? download.done : 0,
        total: downloading ? download.total : 0,
      },
    };
  }
  if (state.status === "notInstalled") {
    const offer = newestOffer(store);
    return {
      ...state,
      latest: offer && releaseOf(offer),
      downloadBytes: offer?.bytes ?? 0,
      diskBytes: (offer?.bytes ?? 0) * UNPACKED,
      error: error ?? lookupError,
    };
  }
  const offer = state.status === "ready" ? updateOffer(store) : null;
  if (!offer) {
    return error ? { ...state, error } : state;
  }
  return {
    ...state,
    status: "updateAvailable",
    latest: releaseOf(offer),
    upToDate: false,
    downloadBytes: offer.bytes,
    error: error ?? state.error,
  };
};

const show = () => {
  shown = withStore(base);
  upstream.useEmissary.setState({ state: shown });
};

if (TAURI_ANDROID) {
  // Upstream's state comes from more places than the functions below (main sends it).
  upstream.useEmissary.subscribe(({ state }) => {
    if (state !== shown) {
      base = state;
      show();
    }
  });
}

/** Shows the download under way until `ended` says so of the progress. */
const watch = async (ended: (now: EngineDownload | null) => boolean) => {
  if (watching) {
    return;
  }
  watching = true;
  try {
    for (;;) {
      const now = await window.launcher.engines.progress();
      if (ended(now)) {
        break;
      }
      download = now?.backend === CLIENT ? now : null;
      show();
      await new Promise((resolve) => window.setTimeout(resolve, LOOK_MS));
    }
  } catch (err) {
    log.warn(err);
  } finally {
    watching = false;
    download = null;
  }
};

/** Looks which versions there are to download. */
const lookUp = async () => {
  const looked = await window.launcher.engines.refresh();
  store = looked.state;
  lookupError = looked.ok ? null : looked.message;
};

/** Reads the state again; `refresh` looks for the versions to download too. */
export async function refreshEmissary(refresh = true): Promise<void> {
  await upstream.refreshEmissary(refresh);
  if (!TAURI_ANDROID) {
    return;
  }
  try {
    const { engines } = window.launcher;
    if (refresh) {
      await lookUp();
    } else {
      store = await engines.list();
    }
    show();
    // One that Settings > Game client started.
    if (!busy && !watching && (await engines.progress())?.backend === CLIENT) {
      void watch((now) => now?.backend !== CLIENT).then(() => refreshEmissary(false));
    }
  } catch (err) {
    log.warn(err);
  }
}

export function watchEmissary() {
  upstream.watchEmissary();
  if (TAURI_ANDROID && store === null) {
    void refreshEmissary(true);
  }
}

/** Download or update from the store. The disc's files, for a version that can't play the image in place, are upstream's. */
export async function installEmissary(): Promise<void> {
  const action = upstream.emissaryAction(shown);
  if (!TAURI_ANDROID || store?.linked || action === "prepare") {
    return upstream.installEmissary();
  }
  if (busy) {
    return;
  }
  const { engines } = window.launcher;
  busy = true;
  error = null;
  try {
    if (!newestOffer(store)) {
      await lookUp();
    }
    // One that is here and only not in use needs no download.
    const here = store?.versions.some((version) => version.backend === CLIENT && version.usable) === true;
    const offer = newestOffer(store);
    if (action !== "update" && here) {
      const outcome = await engines.select({ backend: CLIENT });
      store = outcome.state;
      error = outcome.message;
    } else if (offer) {
      void watch(() => !busy);
      const outcome = await engines.install({ backend: CLIENT, version: offer.version, replace: false });
      store = outcome.state;
      // (Without a message: the player stopped it.)
      error = outcome.ok ? null : outcome.message;
    } else {
      error = lookupError ?? "GitHub has no version of Emissary for this phone.";
    }
  } catch (err) {
    log.warn(err);
    error = messageOf(err);
  } finally {
    busy = false;
    download = null;
  }
  show();
  await refreshEmissary(false);
}

export const cancelEmissary = () => {
  if (download) {
    void window.launcher.engines.cancel().catch(log.warn);
  } else {
    upstream.cancelEmissary();
  }
};
