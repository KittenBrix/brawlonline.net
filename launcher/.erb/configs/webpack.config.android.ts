/**
 * The launcher for the Android app (ANDROID.md): the renderer and the preload as one web bundle for a WebView, with
 * Electron and the Node modules they import replaced by src/android's stand-ins.
 *
 *   npm run build:android   ->   release/android/ (index.html, renderer.js, style.css, assets)
 */
import { readFileSync } from "fs";
import path from "path";
import webpack from "webpack";
import { customizeObject, mergeWithCustomize } from "webpack-merge";

import { withPhoneLayout } from "./phone_layout";
import rendererConfig from "./webpack.config.renderer.prod";
import webpackPaths from "./webpack.paths";

const android = (file: string) => path.join(webpackPaths.srcPath, "android", file);
/** The desktop's plugin loader for a mod without one, read at each build (src/android/syringe_boot.ts). */
const syringe = (file: string) =>
  readFileSync(path.join(webpackPaths.rootPath, "src-tauri/crates/dolphin_mods/src/syringe", file), "base64");

const configuration = mergeWithCustomize({
  customizeObject: customizeObject({ entry: "replace", target: "replace", externals: "replace", output: "merge" }),
})(rendererConfig, {
  target: ["web"],
  externals: [],
  entry: [android("entry.ts"), path.join(webpackPaths.srcRendererPath, "index.tsx")],
  output: {
    path: path.join(webpackPaths.rootPath, "release", "android"),
    library: { type: "var", name: "BrawlOnlineLauncher" },
  },
  resolve: {
    alias: {
      electron$: android("electron_shim.ts"),
      "electron-log$": android("modules/electron_log.ts"),
      "electron-log/renderer$": android("modules/electron_log.ts"),
      "electron-log/main$": android("modules/electron_log.ts"),
      "fs-extra$": android("modules/fs_extra.ts"),
      path$: android("modules/path.ts"),
      crypto$: android("modules/crypto.ts"),
      fs$: android("modules/fs.ts"),
      "fs/promises$": android("modules/fs_promises.ts"),
      zlib$: android("modules/zlib.ts"),
      os$: android("modules/os.ts"),
      "node-stream-zip$": android("modules/stream_zip.ts"),
    },
  },
  plugins: [
    // `node:fs` -> `fs`, so the aliases above apply (webpack does not resolve the node: scheme for the web).
    new webpack.NormalModuleReplacementPlugin(/^node:/, (resource: any) => {
      resource.request = resource.request.replace(/^node:/, "");
    }),
    // The makers' archives' reader (Node's streams): a stand-in that says they are not read on a phone.
    new webpack.NormalModuleReplacementPlugin(/brawlback[\\/]remote_zip$/, android("modules/remote_zip.ts")),
    // The desktop's Tauri bridge (0.2.50 on) and its ipc.ts, whose other side is the Rust app: here the page's own
    // backend modules (main.ts) and the app answer, as before (android/tauri/*, android/ipc.ts). Replaced before
    // resolving: the tsconfig paths plugin would find src/tauri and src/utils before any alias.
    new webpack.NormalModuleReplacementPlugin(/^tauri\/bridge\/(host|files|shell|expose)$/, (resource: any) => {
      resource.request = android(`tauri/${resource.request.split("/").pop()}.ts`);
    }),
    new webpack.NormalModuleReplacementPlugin(/^utils\/ipc$/, (resource: any) => {
      resource.request = android("ipc.ts");
    }),
    // Project+ builds' fingerprints: kept by the desktop's Rust app since 0.2.50, read from there.
    new webpack.NormalModuleReplacementPlugin(/[\\/]pplus_build_fingerprints\.json$/, (resource: any) => {
      resource.request = path.join(
        webpackPaths.rootPath,
        "src-tauri/crates/dolphin_install/data/pplus_build_fingerprints.json",
      );
    }),
    new webpack.ProvidePlugin({ Buffer: ["buffer", "Buffer"] }),
    new webpack.DefinePlugin({
      "process.type": JSON.stringify("renderer"),
      "process.platform": JSON.stringify("android"),
      "process.env.ANDROID_LAUNCHER": JSON.stringify("1"),
      "process.env.SYRINGE_FILES": JSON.stringify({
        bootCodes: syringe("boot_codes.bin"),
        core: syringe("sy_core.rel"),
      }),
    }),
  ],
});

// Set outright: webpack-merge appends arrays.
configuration.target = ["web"];
configuration.externals = [];

// The phone layout (src/android/phone/README.md): our wrappers in place of upstream's pages, our stylesheets last.
export default withPhoneLayout(configuration, "android", [
  android("entry.ts"),
  path.join(webpackPaths.srcRendererPath, "index.tsx"),
]);
