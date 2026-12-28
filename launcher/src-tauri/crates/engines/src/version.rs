//! Versions of clients, of the core and of operating systems, compared as semver does: a prerelease
//! comes before its release.

use std::fmt;

pub use semver::Version;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionError(String);

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" is not a version", self.0)
    }
}

impl std::error::Error for VersionError {}

/// Reads a version as releases and systems write them: `1.4.2`, `v1.4.2-beta.1`, and with parts left
/// out, which are zero (iOS `18.1`, Android `14`).
///
/// A release tag's rebuild number (`android-v0.2.77-1`) is not a part of the version: read here,
/// `0.2.77-1` would be a prerelease, older than 0.2.77.
pub fn parse_version(text: &str) -> Result<Version, VersionError> {
    let error = || VersionError(text.to_owned());
    let bare = text.trim();
    let bare = bare.strip_prefix('v').unwrap_or(bare);
    let (numbers, rest) = bare.split_at(bare.find(['-', '+']).unwrap_or(bare.len()));
    let padding = match numbers.split('.').count() {
        1 => ".0.0",
        2 => ".0",
        _ => "",
    };
    Version::parse(&format!("{numbers}{padding}{rest}")).map_err(|_| error())
}

/// Reads a release's tag, `android-v0.2.77-1`: the version (0.2.77) and the rebuild number, 0 without one.
pub fn parse_tag(tag: &str) -> Result<(Version, u32), VersionError> {
    let tag = tag.trim();
    let text = match tag.split_once("-v") {
        Some((name, rest)) if !name.contains('.') => rest,
        _ => tag,
    };
    if let Some((version, rebuild)) = text.rsplit_once('-') {
        if !rebuild.is_empty() && rebuild.bytes().all(|b| b.is_ascii_digit()) {
            if let (Ok(version), Ok(rebuild)) = (parse_version(version), rebuild.parse()) {
                return Ok((version, rebuild));
            }
        }
    }
    parse_version(text).map(|version| (version, 0)).map_err(|_| VersionError(tag.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        parse_version(text).unwrap()
    }

    #[test]
    fn reads_tags_and_system_versions() {
        assert_eq!(v("1.4.2"), Version::new(1, 4, 2));
        assert_eq!(v("v0.7.10"), Version::new(0, 7, 10));
        assert_eq!(v(" 18.1\n"), Version::new(18, 1, 0));
        assert_eq!(v("14"), Version::new(14, 0, 0));
        assert_eq!(v("v2.0-beta.1").to_string(), "2.0.0-beta.1");
    }

    #[test]
    fn orders_by_number_and_puts_a_prerelease_before_its_release() {
        assert!(v("0.7.9") < v("0.7.10"));
        assert!(v("1.4.1") < v("1.4.2-beta.1"));
        assert!(v("1.4.2-beta.2") < v("1.4.2-beta.10"));
        assert!(v("1.4.2-beta.10") < v("1.4.2"));
    }

    #[test]
    fn a_tags_rebuild_number_is_not_a_prerelease() {
        assert_eq!(parse_tag("android-v0.2.77-1"), Ok((v("0.2.77"), 1)));
        assert_eq!(parse_tag("tauri-android-v0.2.77"), Ok((v("0.2.77"), 0)));
        assert_eq!(parse_tag("v1.4.2-beta.1"), Ok((v("1.4.2-beta.1"), 0)));
        assert_eq!(parse_tag("v1.4.2-beta.1-3"), Ok((v("1.4.2-beta.1"), 3)));
        assert_eq!(parse_tag("1.4.2"), Ok((v("1.4.2"), 0)));
        assert_eq!(parse_tag("android-latest"), Err(VersionError("android-latest".into())));
    }

    #[test]
    fn refuses_what_is_not_a_version() {
        for text in ["", "v", "latest", "1..2", "1.2.3.4", "-1", "1.2.x"] {
            assert_eq!(parse_version(text), Err(VersionError(text.to_owned())), "{text:?}");
        }
        assert_eq!(parse_version("latest").unwrap_err().to_string(), "\"latest\" is not a version");
    }
}
