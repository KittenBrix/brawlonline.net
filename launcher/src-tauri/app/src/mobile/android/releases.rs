//! Android: which of the repository's releases updates this app, and whether what was downloaded is that release
//! (docs/mobile-backends.md, 5.5). Nothing of the system: tests/android_updates.rs runs it on a computer.

use serde_json::Value;

/// The current Android app's releases start "android-v", iOS's "ios-v": neither is this app's.
const TAG: &str = "tauri-android-v";
const SUMS: &str = "SHA256SUMS";

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub tag: String,
    pub code: i64,
    pub apk: String,
    pub apk_url: String,
    pub apk_size: u64,
    pub sums_url: String,
}

impl Release {
    /// "0.2.78", "0.2.78-1".
    pub fn version(&self) -> &str {
        &self.tag[TAG.len()..]
    }
}

/// An app as Android reads it: the one that runs, or a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub code: i64,
    /// The SHA-256 of each certificate it is signed with, sorted.
    pub signers: Vec<String>,
}

impl Package {
    /// AppUpdate.kt's three lines.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.split('\n');
        let (name, code, signers) = (lines.next()?, lines.next()?, lines.next()?);
        let signers = signers.split(',').filter(|signer| !signer.is_empty()).map(str::to_owned).collect();
        Some(Self { name: name.to_owned(), code: code.parse().ok()?, signers })
    }
}

/// The versionCode of a release of this app, as gen/android/app/build.gradle.kts makes it. None: another tag.
pub fn version_code(tag: &str) -> Option<i64> {
    let number = |text: &str, digits: usize| -> Option<i64> {
        let fits = (1..=digits).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
        fits.then(|| text.parse().ok())?
    };
    let version = tag.strip_prefix(TAG)?;
    let (version, build) = match version.split_once('-') {
        Some((version, build)) => (version, number(build, 2).filter(|build| *build > 0)?),
        None => (version, 0),
    };
    let parts: Vec<&str> = version.split('.').collect();
    let [major, minor, patch] = parts[..] else { return None };
    Some(number(major, 3)? * 1_000_000 + number(minor, 2)? * 10_000 + number(patch, 2)? * 100 + build)
}

/// The newest release in GitHub's list that is newer than `installed`: no draft, no prerelease, with SHA256SUMS and an APK
/// for `arch` ("arm64"). Its files' addresses start with `downloads`. One without them (still uploading) is passed over.
pub fn newest(list: &str, installed: i64, arch: &str, downloads: &str) -> Result<Option<Release>, String> {
    let list: Value = serde_json::from_str(list).map_err(|err| format!("the list of releases can't be read: {err}"))?;
    let releases = list.as_array().ok_or("the list of releases is no list")?;
    Ok(releases.iter().filter_map(|release| usable(release, arch, downloads)).filter(|release| release.code > installed).max_by_key(|release| release.code))
}

/// The same from github.com's own page of the releases, for when its API answers no more: the tag of the newest one that
/// is newer than `installed` and not marked as a prerelease or a draft. The page's layout is GitHub's to change: a
/// release whose part of it can't be told is passed over.
pub fn newest_on_page(page: &str, installed: i64) -> Option<String> {
    let parts = page.split("<section id=\"release-").skip(1);
    let tags = parts.filter_map(|part| {
        let (tag, rest) = part.split_once('"')?;
        // (Without the release's own link, or with a mark, it is not one to offer.)
        let marked = ["Label--warning", ">Pre-release<", ">Draft<"].iter().any(|mark| rest.contains(mark));
        let linked = rest.contains(&format!("/releases/tag/{tag}\""));
        Some((version_code(tag)?, tag)).filter(|(code, _)| linked && !marked && *code > installed)
    });
    tags.max_by_key(|(code, _)| *code).map(|(_, tag)| tag.to_owned())
}

/// The release `tag`, whose files are under `folder` (".../releases/download/").
pub fn of_tag(tag: &str, arch: &str, folder: &str, apk_size: u64) -> Option<Release> {
    let apk = format!("BrawlOnline-{tag}-{arch}.apk");
    let url = |file: &str| format!("{folder}{tag}/{file}");
    Some(Release { tag: tag.to_owned(), code: version_code(tag)?, apk_url: url(&apk), apk_size, sums_url: url(SUMS), apk })
}

fn usable(release: &Value, arch: &str, downloads: &str) -> Option<Release> {
    // (Without the two marks it is not what GitHub sends.)
    if release["draft"].as_bool()? || release["prerelease"].as_bool()? {
        return None;
    }
    let tag = release["tag_name"].as_str()?;
    let code = version_code(tag)?;
    let apk = format!("BrawlOnline-{tag}-{arch}.apk");
    let asset = |name: &str| release["assets"].as_array()?.iter().find(|asset| asset["name"].as_str() == Some(name));
    let url = |asset: &Value| asset["browser_download_url"].as_str().filter(|url| url.starts_with(downloads)).map(str::to_owned);
    let (file, sums) = (asset(&apk)?, asset(SUMS)?);
    Some(Release { tag: tag.to_owned(), code, apk_url: url(file)?, apk_size: file["size"].as_u64()?, sums_url: url(sums)?, apk })
}

/// Why the downloaded file, whose hash is `sha256`, is not the one that the release's SHA256SUMS names.
pub fn wrong_file(release: &Release, sums: &str, sha256: &str) -> Option<String> {
    let listed = sums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        (name.trim_start().trim_start_matches('*') == release.apk).then_some(hash)
    });
    match listed {
        None => Some(format!("{SUMS} does not name {}", release.apk)),
        Some(listed) if !listed.eq_ignore_ascii_case(sha256) => Some("its SHA-256 is another one".to_owned()),
        Some(_) => None,
    }
}

/// Why the downloaded package must not go to the system's installer. `package`: None when Android can't read it, which
/// is also its answer for a signature that does not hold.
pub fn wrong_package(release: &Release, installed: &Package, package: Option<&Package>) -> Option<String> {
    let Some(package) = package else { return Some("Android can't read it as an app".to_owned()) };
    if package.name != installed.name {
        Some(format!("it is another app, {}", package.name))
    } else if package.code != release.code {
        Some(format!("it is version {}, not the release's {}", package.code, release.code))
    } else if package.code <= installed.code {
        Some(format!("it is not newer than this app, {}", installed.code))
    } else if package.signers.is_empty() || package.signers != installed.signers {
        Some("it is signed with another key than this app".to_owned())
    } else {
        None
    }
}
