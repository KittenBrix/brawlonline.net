/**
 * The Tauri mobile apps' one page, iOS's and the Tauri Android app's (src-tauri/app/gen/apple/scripts/build-page.sh): the desktop's (webpack.config.renderer.prod.ts)
 * with the phone layout the Android app has too (phone_layout.ts).
 */
import path from "path";

import { withPhoneLayout } from "./phone_layout";
import rendererConfig from "./webpack.config.renderer.prod";
import webpackPaths from "./webpack.paths";

export default withPhoneLayout(rendererConfig, "ios", [path.join(webpackPaths.srcRendererPath, "index.tsx")]);
