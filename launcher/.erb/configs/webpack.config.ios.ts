/**
 * The launcher for the iOS app (docs/ios.md): the same web bundle as Android (webpack.config.android.ts), built from
 * src/mobile's platform-neutral entry and shims. The two bundles differ only in `process.platform` and the
 * IOS_LAUNCHER/ANDROID_LAUNCHER build flags; electron_shim.ts picks the native bridge (AndroidLauncherBridge or
 * IOSLauncherBridge) at run time, so the output is otherwise identical.
 *
 *   npm run build:ios   ->   release/ios/ (index.html, renderer.js, style.css, assets)
 */
import path from "path";
import webpack from "webpack";
import { customizeObject, mergeWithCustomize } from "webpack-merge";

import rendererConfig from "./webpack.config.renderer.prod";
import webpackPaths from "./webpack.paths";

const mobile = (file: string) => path.join(webpackPaths.srcPath, "mobile", file);

const configuration = mergeWithCustomize({
  customizeObject: customizeObject({ entry: "replace", target: "replace", externals: "replace", output: "merge" }),
})(rendererConfig, {
  target: ["web"],
  externals: [],
  entry: [mobile("entry.ts"), path.join(webpackPaths.srcRendererPath, "index.tsx")],
  output: {
    path: path.join(webpackPaths.rootPath, "release", "ios"),
    library: { type: "var", name: "BrawlOnlineLauncher" },
  },
  resolve: {
    alias: {
      electron$: mobile("electron_shim.ts"),
      "electron-log$": mobile("modules/electron_log.ts"),
      "electron-log/renderer$": mobile("modules/electron_log.ts"),
      "electron-log/main$": mobile("modules/electron_log.ts"),
      "fs-extra$": mobile("modules/fs_extra.ts"),
      path$: mobile("modules/path.ts"),
      crypto$: mobile("modules/crypto.ts"),
      fs$: mobile("modules/fs.ts"),
      "fs/promises$": mobile("modules/fs_promises.ts"),
      zlib$: mobile("modules/zlib.ts"),
      os$: mobile("modules/os.ts"),
      "node-stream-zip$": mobile("modules/stream_zip.ts"),
    },
  },
  plugins: [
    // `node:fs` -> `fs`, so the aliases above apply (webpack does not resolve the node: scheme for the web).
    new webpack.NormalModuleReplacementPlugin(/^node:/, (resource: any) => {
      resource.request = resource.request.replace(/^node:/, "");
    }),
    // The makers' archives' reader (Node's streams): a stand-in that says they are not read on a phone.
    new webpack.NormalModuleReplacementPlugin(/brawlback[\\/]remote_zip$/, mobile("modules/remote_zip.ts")),
    new webpack.ProvidePlugin({ Buffer: ["buffer", "Buffer"] }),
    new webpack.DefinePlugin({
      "process.type": JSON.stringify("renderer"),
      "process.platform": JSON.stringify("ios"),
      "process.env.ANDROID_LAUNCHER": JSON.stringify(""),
      "process.env.IOS_LAUNCHER": JSON.stringify("1"),
    }),
  ],
});

// Set outright: webpack-merge appends arrays.
configuration.entry = [mobile("entry.ts"), path.join(webpackPaths.srcRendererPath, "index.tsx")];
configuration.target = ["web"];
configuration.externals = [];

export default configuration;
