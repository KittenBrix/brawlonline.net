import { mkdtemp, readFile, rm } from "fs/promises";
import os from "os";
import path from "path";
import { afterEach, beforeEach, expect, test } from "vitest";

import { CREATE_ROOM } from "../dolphin/hand_off_target";
import { requestPath } from "../dolphin/room_handoff";
import { requestRoom } from "./room_request";

let dir: string;
beforeEach(async () => {
  dir = await mkdtemp(path.join(os.tmpdir(), "room-request-"));
});
afterEach(() => rm(dir, { recursive: true, force: true }));

const written = async () => JSON.parse(await readFile(requestPath(dir), "utf8"));

test("a public room says nothing of who can see it", async () => {
  for (const visibility of [undefined, "public"] as const) {
    await requestRoom(dir, CREATE_ROOM, undefined, visibility);
    expect(await written()).not.toHaveProperty("public");
  }
});

test("a private, friends only or invite only room is never a listed one", async () => {
  await requestRoom(dir, CREATE_ROOM, undefined, "private");
  expect(await written()).toMatchObject({ kind: "create", public: false });
  expect(await written()).not.toHaveProperty("friends");
  await requestRoom(dir, CREATE_ROOM, undefined, "friends");
  expect(await written()).toMatchObject({ public: false, friends: true });
  const req = await requestRoom(dir, CREATE_ROOM, undefined, "invite");
  expect(await written()).toMatchObject({
    id: req.id,
    public: false,
    invite: true,
  });
});
