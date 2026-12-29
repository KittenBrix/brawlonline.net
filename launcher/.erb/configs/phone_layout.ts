/**
 * The phone layout of upstream's pages (src/android/phone/README.md), for the two bundles that have it: the Android app's
 * (webpack.config.android.ts) and the iOS app's page (webpack.config.renderer.ios.ts). The desktop's page
 * (webpack.config.renderer.prod.ts) has none of it, and upstream's files need no edits for it:
 *
 * - every import of an upstream module named here gets our wrapper, which renders upstream's own and adds or replaces
 *   the phone's parts (the wrapper's own import of the module is left alone);
 * - CSS modules' classes are named "<file>__<class>", so our stylesheets can style upstream's pages;
 * - our stylesheets come last in style.css, so they win over a page's own rule of the same selector.
 */
import fs from "fs";
import path from "path";
import type webpack from "webpack";

import webpackPaths from "./webpack.paths";

type PhoneSwap = {
  /** The end of upstream's file, as resolved: "/renderer/app/shell/sidebar.tsx". */
  file: RegExp;
  /** Our module in its place. */
  by: string;
  /** Only in the file whose path matches (everywhere without it). */
  within?: RegExp;
};

const phone = (file: string) => path.join(webpackPaths.srcPath, "android", "phone", file);

/** Both phone apps (src/android/phone/shared/). */
export const SHARED_SWAPS: PhoneSwap[] = [
  { file: /\/renderer\/app\/shell\/sidebar\.tsx$/, by: phone("shared/sidebar.tsx") },
  { file: /\/renderer\/app\/shell\/players_rail\.tsx$/, by: phone("shared/players_rail.tsx") },
  {
    file: /\/renderer\/lib\/controller\/use_controller_mode\.ts$/,
    by: phone("shared/controller_layout.ts"),
    within: /\/renderer\/app\/app\.tsx$/,
  },
  { file: /\/renderer\/pages\/home\/mods\/games_rail\.tsx$/, by: phone("shared/games_rail.tsx") },
  { file: /\/renderer\/pages\/home\/mods\/mods_view\.tsx$/, by: phone("shared/mods_view.tsx") },
  { file: /\/renderer\/pages\/settings\/settings_page\.tsx$/, by: phone("shared/settings_page.tsx") },
  {
    file: /\/renderer\/pages\/settings\/(addons_settings\/addons_settings|dolphin_settings\/dolphin_settings|game_settings\/input_display_setting|game_settings\/play_project_plus_with_setting|settings_kit)\.tsx$/,
    by: phone("shared/settings_parts.tsx"),
  },
  {
    file: /\/renderer\/(initialize_app|lib\/dolphin\/dolphin|lib\/dolphin\/handle_dolphin_exit_code)\.messages\.ts$/,
    by: phone("shared/dolphin_words.ts"),
  },
  {
    file: /\/renderer\/pages\/settings\/help_page\/support_box\/support_box\.messages\.ts$/,
    by: phone("shared/support_box_messages.ts"),
  },
];

/** The Android app alone. */
export const ANDROID_SWAPS: PhoneSwap[] = [
  { file: /\/renderer\/pages\/play\/play_page\.tsx$/, by: phone("play_page.tsx") },
  { file: /\/renderer\/pages\/leaderboard\/leaderboard_page\.tsx$/, by: phone("leaderboard_page.tsx") },
  // The Skins page, and the parts of it a phone has another of (or none).
  { file: /\/renderer\/pages\/skins\/skins_page\.tsx$/, by: phone("skins_page.tsx") },
  {
    file: /\/renderer\/pages\/skins\/(costume_picker|generate_art|import_button|marks|picture_menu|place_button|use_auto_art|viewer)\.tsx?$/,
    by: phone("skins_parts.tsx"),
  },
];

/**
 * The Tauri apps alone (src/android/phone/tauri/): what the Tauri Android app has beyond SHARED_SWAPS; on iOS, which has
 * the same bundle, each is upstream's own.
 */
export const TAURI_SWAPS: PhoneSwap[] = [
  { file: /\/renderer\/lib\/emissary\/use_emissary\.ts$/, by: phone("tauri/use_emissary.ts") },
  { file: /\/renderer\/lib\/social\/android_alerts\.ts$/, by: phone("tauri/android_alerts.ts") },
  { file: /\/renderer\/pages\/play\/play_page\.tsx$/, by: phone("tauri/play_page.tsx") },
  { file: /\/renderer\/pages\/leaderboard\/leaderboard_page\.tsx$/, by: phone("tauri/leaderboard_page.tsx") },
  { file: /\/renderer\/pages\/skins\/skins_page\.tsx$/, by: phone("tauri/skins_page.tsx") },
  {
    file: /\/renderer\/pages\/skins\/(generate_art|picture_menu|use_auto_art|viewer)\.tsx?$/,
    by: phone("tauri/skins_parts.tsx"),
  },
];

const slashes = (file: string) => file.replace(/\\/g, "/");

/** Matched by the resolved file, so any way of importing the module gets the wrapper. */
class PhoneSwaps {
  private readonly swaps: PhoneSwap[];

  constructor(swaps: PhoneSwap[]) {
    // The robot takes out a wrapper that a desktop release broke (.github/auto-update/repair-launcher.sh): upstream's
    // own module stays then.
    this.swaps = swaps.filter(({ by }) => fs.existsSync(by));
  }

  apply(compiler: webpack.Compiler) {
    compiler.hooks.normalModuleFactory.tap("PhoneSwaps", (factory) => {
      factory.hooks.afterResolve.tap("PhoneSwaps", (data) => {
        const created = data.createData as {
          resource?: string;
          request?: string;
          userRequest?: string;
          context?: string;
          resourceResolveData?: { path?: string; context?: unknown };
        };
        const resource = created.resource?.split("?")[0] ?? "";
        const issuer = data.contextInfo.issuer;
        const by = this.swaps.find(
          ({ file, within }) => file.test(slashes(resource)) && (!within || within.test(slashes(issuer))),
        )?.by;
        if (!by || issuer === by) {
          return;
        }
        const swap = (s?: string) => (s ? s.split(resource).join(by) : s);
        created.request = swap(created.request);
        created.userRequest = swap(created.userRequest);
        created.resource = swap(created.resource);
        // The wrapper's own relative imports from its folder, not the module's.
        created.context = path.dirname(by);
        if (created.resourceResolveData) {
          created.resourceResolveData.path = by;
        }
      });
    });
  }
}

/**
 * CSS modules' class names: "<file>__<class>" (play_page.module.css's .head is play_page__head) instead of a hash. A file
 * name two modules share gets its folder's too ("<folder>_<file>__<class>"); src/android/phone/check_phone_layout.mjs
 * reports a class the phone layout names that upstream no longer has.
 */
function nameClasses(configuration: webpack.Configuration) {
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
  const stableModuleName = (resourcePath: string): string => {
    const base = path.basename(resourcePath).replace(/\.module\.s?css$/, "");
    return (moduleNames.get(base) ?? 0) > 1 ? `${path.basename(path.dirname(resourcePath))}_${base}` : base;
  };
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
}

/** Gives a page's config the phone layout: `entry` its scripts, which our stylesheets follow. */
export function withPhoneLayout(
  configuration: webpack.Configuration,
  app: "android" | "ios",
  entry: string[],
): webpack.Configuration {
  configuration.entry = [
    ...entry,
    phone("shared/back.ts"),
    ...(app === "android" ? [] : [phone("tauri/page_marks.ts")]),
    phone("shared/shared.css"),
    phone("phone.css"),
  ];
  configuration.plugins = [
    ...(configuration.plugins ?? []),
    new PhoneSwaps([...SHARED_SWAPS, ...(app === "android" ? ANDROID_SWAPS : TAURI_SWAPS)]),
  ];
  nameClasses(configuration);
  return configuration;
}
