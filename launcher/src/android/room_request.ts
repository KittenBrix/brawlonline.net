// room_request.ts - the room or queue for the game about to start, with who can see a new room (the desktop's
// room_handoff.rs write_room_request). An older game only reads `public`, so there its a private room, never a listed one.
import { rename, writeFile } from "fs/promises";

import type { RoomVisibility } from "../dolphin/hand_off_target";
import { requestPath, writeRoomRequest } from "../dolphin/room_handoff";

export async function requestRoom(onlineDir: string, code: string, ruleset?: string, visibility?: RoomVisibility) {
  const hidden = visibility !== undefined && visibility !== "public";
  const req = await writeRoomRequest(onlineDir, code, new Date(), ruleset, hidden);
  if (visibility === "friends" || visibility === "invite") {
    const file = requestPath(onlineDir);
    const tmp = `${file}.${req.id}.tmp`;
    await writeFile(tmp, JSON.stringify({ ...req, [visibility]: true }, null, 2));
    await rename(tmp, file);
  }
  return req;
}
