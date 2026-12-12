import path from "path";

import { IniFile } from "../config/ini_file";
import type { DolphinControllers, ModsController, SetUpController } from "./types";

/** Dolphin's SI device numbers (SI_Device.h) for a GameCube port. */
const SIDEVICE_GC_CONTROLLER = 6;
const SIDEVICE_WIIU_ADAPTER = 12;
/** Our Dolphin's default for a port with no setting: the GameCube controller adapter. */
const SIDEVICE_DEFAULT = SIDEVICE_WIIU_ADAPTER;
/** Dolphin's Wii Remote sources (Wiimote.h); a Wii Remote with no setting is None. */
const WIIMOTE_EMULATED = 1;
const WIIMOTE_REAL = 2;

/** A device as Dolphin names it (`XInput/0/Gamepad`, `SDL/1/Xbox Series X Controller`) the way a
 * player calls it. */
export function deviceLabel(device: string): string {
  const parts = device.split("/");
  if (parts.length < 3) {
    return device || "No device";
  }
  const [source, id] = parts;
  const name = parts.slice(2).join("/");
  const nth = id !== "0" && /^\d+$/.test(id) ? ` ${Number(id) + 1}` : "";
  if (/keyboard/i.test(name)) {
    return "Keyboard";
  }
  // Android's on-screen buttons (its Dolphin's touch controls).
  if (/touchscreen/i.test(name)) {
    return "Touch controls";
  }
  if (source === "XInput") {
    return `Xbox controller${nth}`;
  }
  if (source === "Bluetooth" && name === "Wii Remote") {
    return `Wii Remote${nth}`;
  }
  return `${name}${nth}`;
}

/** The extension Dolphin's emulated Wii Remote has (`[WiimoteN] Extension`), for its label. */
function extensionLabel(extension: string): string | null {
  switch (extension.trim().toLowerCase()) {
    case "nunchuk":
      return "Nunchuk";
    case "classic":
      return "Classic Controller";
    default:
      return null;
  }
}

/** A GameCube port's device when Dolphin.ini doesn't name one: our Dolphin's defaults (MainSettings.cpp), the adapter
 * on every port, except on Android, where port 1 is a standard controller (its touch controls) and the others none. */
export type SiDefaults = { first: number; others: number };
const DESKTOP_SI_DEFAULTS: SiDefaults = { first: SIDEVICE_DEFAULT, others: SIDEVICE_DEFAULT };
export const ANDROID_SI_DEFAULTS: SiDefaults = { first: SIDEVICE_GC_CONTROLLER, others: 0 };

/**
 * The controllers set up in Dolphin's Controllers settings (the netplay User folder's
 * `Config/Dolphin.ini`, `GCPadNew.ini`, `WiimoteNew.ini`), folded by kind: the GameCube ports
 * that have a standard controller or the adapter, and the Wii Remotes that are emulated or real,
 * in order. Dolphin plays the first of the kind plugged in (Machine::PickLocal).
 */
export async function readDolphinControllers(
  userFolder: string,
  siDefaults: SiDefaults = DESKTOP_SI_DEFAULTS,
): Promise<DolphinControllers> {
  const config = path.join(userFolder, "Config");
  const [dolphin, gcPads, wiimotes] = await Promise.all([
    IniFile.init(path.join(config, "Dolphin.ini")),
    IniFile.init(path.join(config, "GCPadNew.ini")),
    IniFile.init(path.join(config, "WiimoteNew.ini")),
  ]);
  const gc: SetUpController[] = [];
  const core = dolphin.getSection("Core");
  for (let i = 0; i < 4; i++) {
    const fallback = i === 0 ? siDefaults.first : siDefaults.others;
    const si = Number(core?.get(`SIDevice${i}`, String(fallback)) ?? fallback);
    if (si === SIDEVICE_WIIU_ADAPTER) {
      gc.push({ index: i + 1, device: "GameCube adapter", label: "GameCube adapter" });
    } else if (si === SIDEVICE_GC_CONTROLLER) {
      const device = gcPads.getSection(`GCPad${i + 1}`)?.get("Device", "") ?? "";
      gc.push({ index: i + 1, device, label: deviceLabel(device) });
    }
  }
  const wiimote: SetUpController[] = [];
  for (let i = 0; i < 4; i++) {
    const section = wiimotes.getSection(`Wiimote${i + 1}`);
    const source = Number(section?.get("Source", "0") ?? 0);
    if (source === WIIMOTE_REAL) {
      wiimote.push({ index: i + 1, device: "", label: "Real Wii Remote", real: true });
    } else if (source === WIIMOTE_EMULATED) {
      const device = section?.get("Device", "") ?? "";
      const kind = (section?.get("Extension", "") ?? "").trim().toLowerCase();
      const extension = extensionLabel(kind);
      const label = deviceLabel(device);
      wiimote.push({
        index: i + 1,
        device,
        label: extension ? `${label} + ${extension}` : label,
        ...(kind === "nunchuk" || kind === "classic" ? { extension: kind } : {}),
      });
    }
  }
  return { gc, wiimote };
}

/** The kind to play when the player never picked one: a Wii Remote if only that is set up. */
export function defaultControllerKind(controllers: DolphinControllers): ModsController {
  return controllers.wiimote.length > 0 && controllers.gc.length === 0 ? "wiimote" : "gc";
}
