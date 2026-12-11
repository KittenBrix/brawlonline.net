// remote_zip.ts - dolphin/brawlback/remote_zip.ts in the Android bundle: the makers' archives (zip) are read by
// Range requests through Node's streams, which the page has not. A built-in game's download takes our store's route
// instead (android/games.ts); these say so if asked.
export type { ExtractItem, RemoteZip, ZipEntry } from "../../dolphin/brawlback/remote_zip";

const unavailable = async (): Promise<never> => {
  throw new Error("The makers' archives are not read on a phone.");
};
export const openRemoteZip = unavailable;
export const extractRemoteEntries = unavailable;
export const extractLargeEntry = unavailable;
export const readableMethod = (_method: number): boolean => false;
export const downloadBytes = (items: readonly { entry: { compressedSize: number } }[]): number =>
  items.reduce((n, i) => n + i.entry.compressedSize, 0);
