// stream_zip.ts - node-stream-zip's `async` reader in the Android bundle, for small archives the page reads whole
// (Project Punch's release, a few MB): the file read through the app (fs.ts), its entries by jszip.
import JSZip from "jszip";

import { promises } from "./fs";

type Entry = { name: string; isDirectory: boolean; size: number };

class AsyncStreamZip {
  private zip: Promise<JSZip>;

  constructor(options: { file: string; storeEntries?: boolean }) {
    this.zip = promises
      .readFile(options.file)
      .then((data: Uint8Array) => JSZip.loadAsync(data));
  }

  async entries(): Promise<Record<string, Entry>> {
    const zip = await this.zip;
    const out: Record<string, Entry> = {};
    for (const file of Object.values(zip.files)) {
      const size = (file as any)._data?.uncompressedSize ?? 0;
      out[file.name] = { name: file.name, isDirectory: file.dir, size };
    }
    return out;
  }

  async entryData(name: string): Promise<Buffer> {
    const file = (await this.zip).file(name);
    if (!file) {
      throw new Error(`no entry ${name}`);
    }
    return Buffer.from(await file.async("uint8array"));
  }

  async close(): Promise<void> {}
}

export const async = AsyncStreamZip;
export default { async: AsyncStreamZip };
