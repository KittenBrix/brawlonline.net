// desktop_backend_main.ts - what the page still answers itself with the desktop's backend on (desktop_backend.ts), in
// main.ts's place: the few calls that on a phone are the page's to know, or that a phone does not have.
import { gameOpenNow } from "@/lib/dolphin/use_dolphin_store";

import { ipc_brawlbackGetState } from "../dolphin/brawlback/ipc";
import { ipc_netplayFocused } from "../dolphin/ipc";
import { ipc_getGameStageIcons } from "../game_assets/ipc";
import { ipc_listSystemFonts } from "../main/ipc";
import {
  ipc_multiviewDragEnd,
  ipc_multiviewDragStart,
  ipc_multiviewGetState,
  ipc_multiviewOpen,
} from "../spectate/ipc";
// The games the player added on the phone.
import "./desktop_other_games";
import { NO_BRAWLBACK } from "./brawlback_state";
import { setupControllerMode } from "./controller_mode";

setupControllerMode();
// A phone's game is in front while it is open.
ipc_netplayFocused.main!.handle(async () => ({ focused: gameOpenNow() }));
// A window of several spectated games: the desktop's.
ipc_multiviewGetState.main!.handle(async () => ({ state: { open: false } }));
ipc_multiviewOpen.main!.handle(async () => {
  throw new Error("Multiview is on the desktop only.");
});
ipc_multiviewDragStart.main!.handle(async () => ({ open: false }));
ipc_multiviewDragEnd.main!.handle(async () => ({ cell: null }));
ipc_brawlbackGetState.main!.handle(async () => NO_BRAWLBACK);
// A web view can't use the phone's fonts by name.
ipc_listSystemFonts.main!.handle(async () => ({ families: [] }));
// A mod's stage icons: none, so the stage pickers show the names (as main.ts).
ipc_getGameStageIcons.main!.handle(async () => ({ stages: null }));
