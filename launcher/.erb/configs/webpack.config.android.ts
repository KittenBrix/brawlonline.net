/**
 * The launcher for the Android app (ANDROID.md): the renderer and the preload as one web bundle for a WebView, with
 * Electron and the Node modules they import replaced by src/android's stand-ins.
 *
 *   npm run build:android   ->   release/android/ (index.html, renderer.js, style.css, assets)
 */
import fs from "fs";
import path from "path";
import webpack from "webpack";
import { customizeObject, mergeWithCustomize } from "webpack-merge";

import rendererConfig from "./webpack.config.renderer.prod";
import webpackPaths from "./webpack.paths";

const android = (file: string) => path.join(webpackPaths.srcPath, "android", file);

/** Upstream's page modules and the Android wrappers the phone layout swaps in for them (src/android/phone/). */
const PHONE_PAGES: [RegExp, string][] = [
  [/[\\/]renderer[\\/]pages[\\/]play[\\/]play_page\.tsx$/, android("phone/play_page.tsx")],
  [/[\\/]renderer[\\/]pages[\\/]leaderboard[\\/]leaderboard_page\.tsx$/, android("phone/leaderboard_page.tsx")],
  // The Skins page, and the parts of it a phone has another of (or none).
  [/[\\/]renderer[\\/]pages[\\/]skins[\\/]skins_page\.tsx$/, android("phone/skins_page.tsx")],
  [
    /[\\/]renderer[\\/]pages[\\/]skins[\\/](costume_picker|generate_art|import_button|marks|picture_menu|place_button|texture_packs|use_auto_art|viewer)\.tsx?$/,
    android("phone/skins_parts.tsx"),
  ],
  [/[\\/]renderer[\\/]pages[\\/](music[\\/]music_page|stages[\\/]stages_page)\.tsx$/, android("phone/skins_parts.tsx")],
];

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
    // Upstream's pages that the phone layout adds to (src/android/phone/README.md): every import of the page gets the
    // Android wrapper beside phone.css, which renders upstream's page (its own import is left alone) and adds the
    // phone's parts. Matched by the resolved file, so any way of importing the page gets it.
    {
      apply(compiler: webpack.Compiler) {
        compiler.hooks.normalModuleFactory.tap("PhonePages", (factory) => {
          factory.hooks.afterResolve.tap("PhonePages", (data) => {
            const created = data.createData as {
              resource?: string;
              request?: string;
              userRequest?: string;
              context?: string;
              resourceResolveData?: { path?: string; context?: unknown };
            };
            const resource = created.resource?.split("?")[0] ?? "";
            const wrapper = PHONE_PAGES.find(([page]) => page.test(resource))?.[1];
            if (!wrapper || data.contextInfo.issuer === wrapper) {
              return;
            }
            const swap = (s?: string) => (s ? s.split(resource).join(wrapper) : s);
            created.request = swap(created.request);
            created.userRequest = swap(created.userRequest);
            created.resource = swap(created.resource);
            // The wrapper's own relative imports from its folder, not the page's.
            created.context = path.dirname(wrapper);
            if (created.resourceResolveData) {
              created.resourceResolveData.path = wrapper;
            }
          });
        });
      },
    },
    new webpack.ProvidePlugin({ Buffer: ["buffer", "Buffer"] }),
    new webpack.DefinePlugin({
      "process.type": JSON.stringify("renderer"),
      "process.platform": JSON.stringify("android"),
      "process.env.ANDROID_LAUNCHER": JSON.stringify("1"),
    }),
  ],
});

// Set outright: webpack-merge appends arrays. The phone layout's stylesheet last (src/android/phone/phone.css), so its
// rules come after the pages' own in style.css, as when they were written at the end of each page's .module.css.
configuration.entry = [
  android("entry.ts"),
  path.join(webpackPaths.srcRendererPath, "index.tsx"),
  android("phone/phone.css"),
];
configuration.target = ["web"];
configuration.externals = [];

/**
 * CSS modules' class names, in this bundle only: "<file>__<class>" (play_page.module.css's .head is play_page__head)
 * instead of a hash, so the Android-only phone layout (src/android/phone/: phone.css, and the pages' Android wrappers)
 * can style and find upstream's pages without editing their files, which conflicted with nearly every desktop release
 * (docs/android-hooks-updater.md). A file name two modules share gets its folder's too ("<folder>_<file>__<class>");
 * src/android/phone/check_phone_layout.mjs reports a class the phone layout names that upstream no longer has.
 */
const moduleNames = new Map<string, number>();
(function count(dir: string) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      count(full);
    } else if (/\.module\.s?css$/.test(entry.name)) {
      const base = entry.name.replace(/\.module\.s?css$/, "");
      moduleNames.set(base, (moduleNames.get(base) ?? 0) + 1);
    }
  }
})(webpackPaths.srcPath);
function stableModuleName(resourcePath: string): string {
  const base = path.basename(resourcePath).replace(/\.module\.s?css$/, "");
  return (moduleNames.get(base) ?? 0) > 1 ? `${path.basename(path.dirname(resourcePath))}_${base}` : base;
}
for (const rule of configuration.module?.rules ?? []) {
  if (!rule || typeof rule !== "object" || !(rule.include instanceof RegExp) || !rule.include.test("x.module.css")) {
    continue;
  }
  for (const use of Array.isArray(rule.use) ? rule.use : []) {
    if (use && typeof use === "object" && use.loader === "css-loader") {
      use.options = {
        ...(use.options as object),
        modules: {
          getLocalIdent: (context: { resourcePath: string }, _name: string, local: string) =>
            `${stableModuleName(context.resourcePath)}__${local}`,
        },
      };
    }
  }
}

export default configuration;
