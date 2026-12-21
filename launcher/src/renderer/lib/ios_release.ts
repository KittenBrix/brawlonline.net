import { IOS_RELEASES_REPO } from "@common/product";
import log from "electron-log";

/** Every iOS release, newest first, as GitHub lists them: the fallback when the newest can't be looked up. */
export const IOS_RELEASES_URL = `https://github.com/${IOS_RELEASES_REPO}/releases?q=ios-v&expanded=true`;

type GitHubRelease = {
  tag_name: string;
  html_url: string;
  draft: boolean;
  prerelease: boolean;
};

/**
 * The newest published iOS release's page (tag ios-v<appVersion>[-n], not a prerelease). The repository's releases
 * mix Android's and iOS's, newest first, so the first iOS one in the list is the newest.
 */
export const latestIosReleaseUrl = async (): Promise<string> => {
  try {
    const response = await fetch(`https://api.github.com/repos/${IOS_RELEASES_REPO}/releases?per_page=50`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) {
      throw new Error(`GitHub releases: HTTP ${response.status}`);
    }
    const releases = (await response.json()) as GitHubRelease[];
    const latest = releases.find(
      (release) => release.tag_name.startsWith("ios-v") && !release.draft && !release.prerelease,
    );
    return latest?.html_url ?? IOS_RELEASES_URL;
  } catch (err) {
    log.warn(err);
    return IOS_RELEASES_URL;
  }
};

/** iOS updates through SideStore (or by hand), not from the launcher: the logo opens the newest release's page. */
export const openLatestIosRelease = async (): Promise<void> => {
  await window.launcher.shell.openExternal(await latestIosReleaseUrl());
};
