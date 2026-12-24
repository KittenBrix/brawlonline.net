// skins_page.tsx - the Skins page in the Android app: upstream's page as it is, marked for its rules in phone.css. The
// parts of it that differ on a phone are in skins_parts.tsx (README.md beside this file; webpack.config.android.ts).
import React from "react";

import { SkinsPage as UpstreamSkinsPage } from "@/pages/skins/skins_page";

// eslint-disable-next-line import/export
export * from "@/pages/skins/skins_page";

// (iOS has this bundle too, and its page is upstream's.)
const IOS = window.launcher?.bootstrap?.isIos === true;

// eslint-disable-next-line import/export
export const SkinsPage = (props: React.ComponentProps<typeof UpstreamSkinsPage>) =>
  IOS ? (
    <UpstreamSkinsPage {...props} />
  ) : (
    <div className="android-skins">
      <UpstreamSkinsPage {...props} />
    </div>
  );
