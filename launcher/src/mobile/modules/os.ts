// os for the Android and iOS bundles: the app's folders and the phone's basics.
import { mobilePlatform, nativeBridge } from "../electron_shim";

function paths(): Record<string, string> {
  return JSON.parse(nativeBridge().sendSync("android:paths", "null") || "{}");
}
export const tmpdir = () => paths().cache;
export const homedir = () => paths().data;
export const platform = () => mobilePlatform();
export const arch = () => "arm64";
export const type = () => (mobilePlatform() === "ios" ? "Darwin" : "Linux");
export const release = () => "";
export const hostname = () => mobilePlatform();
export const EOL = "\n";
export const cpus = () => [] as unknown[];
export const totalmem = () => 0;
export const freemem = () => 0;
export default { tmpdir, homedir, platform, arch, type, release, hostname, EOL, cpus, totalmem, freemem };
