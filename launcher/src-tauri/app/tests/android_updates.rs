//! What the Android app's updater decides without Android (src/mobile/android/releases.rs), on a computer.

#[path = "../src/mobile/android/releases.rs"]
mod releases;

use releases::*;
use serde_json::{json, Value};

const DOWNLOADS: &str = "https://github.com/";
/// 0.2.77.
const INSTALLED: i64 = 27_700;

fn release(tag: &str) -> Value {
    let asset = |name: String| json!({ "name": name, "size": 5, "browser_download_url": format!("{DOWNLOADS}a/b/releases/download/{tag}/{name}") });
    json!({
        "tag_name": tag, "draft": false, "prerelease": false,
        "assets": [asset(format!("BrawlOnline-{tag}-arm64.apk")), asset("SHA256SUMS".into())],
    })
}

fn found(list: Value) -> Option<String> {
    newest(&list.to_string(), INSTALLED, "arm64", DOWNLOADS).unwrap().map(|release| release.tag)
}

fn offered() -> Release {
    newest(&json!([release("tauri-android-v0.2.78")]).to_string(), INSTALLED, "arm64", DOWNLOADS).unwrap().unwrap()
}

#[test]
fn a_tag_has_the_versioncode_that_gradle_makes() {
    assert_eq!(version_code("tauri-android-v0.2.77"), Some(27_700));
    assert_eq!(version_code("tauri-android-v0.2.77-3"), Some(27_703));
    assert_eq!(version_code("tauri-android-v12.34.56-78"), Some(12_345_678));
    for other in [
        "android-v0.2.99", "ios-v0.2.99", "xtauri-android-v0.2.99", "tauri-android-v0.2", "tauri-android-v0.2.99.1", "tauri-android-v0.2.100",
        "tauri-android-v0.2.99-0", "tauri-android-v0.2.99-", "tauri-android-v0.2.99-100", "tauri-android-v0.2.+9", "tauri-android-v0.2.99-rc1", "",
    ] {
        assert_eq!(version_code(other), None, "{other}");
    }
}

#[test]
fn the_newest_newer_release_is_found_wherever_it_is_in_the_list() {
    let list = json!([release("tauri-android-v0.2.78"), release("tauri-android-v0.2.80-1"), release("tauri-android-v0.2.80"), release("tauri-android-v0.2.79")]);
    assert_eq!(found(list).as_deref(), Some("tauri-android-v0.2.80-1"));
    assert_eq!(offered().version(), "0.2.78");
}

#[test]
fn the_installed_version_and_older_ones_are_no_update() {
    assert_eq!(found(json!([release("tauri-android-v0.2.77"), release("tauri-android-v0.2.76-9")])), None);
    assert_eq!(found(json!([])), None);
}

/// github.com's page of the releases, cut down to what is read of each.
fn on_page(releases: &[(&str, &str)]) -> Option<String> {
    let part = |(tag, label): &(&str, &str)| {
        let label = if label.is_empty() { String::new() } else { format!("<span class=\"Label Label--{label}</span>") };
        format!("<section id=\"release-{tag}\" aria-labelledby=\"hd-1\"><a href=\"/a/b/releases/tag/{tag}\">x</a>{label}<p>Prerelease: not yet.</p></section>")
    };
    newest_on_page(&format!("<html>{}", releases.iter().map(part).collect::<String>()), INSTALLED)
}

#[test]
fn a_release_is_found_on_the_page_when_the_list_can_not_be_had() {
    const PRE: &str = "warning Label--large\">Pre-release";
    let latest = ("tauri-android-v0.2.78", "success Label--large\">Latest");
    assert_eq!(on_page(&[("tauri-android-v0.2.79", PRE), latest, ("tauri-android-v0.2.77", "")]).as_deref(), Some("tauri-android-v0.2.78"));
    assert_eq!(on_page(&[latest, ("tauri-android-v0.2.79-1", "")]).as_deref(), Some("tauri-android-v0.2.79-1"));
    assert_eq!(on_page(&[("tauri-android-v0.2.79", PRE), ("android-v0.2.99", ""), ("tauri-android-v0.2.76", "")]), None);
    assert_eq!(newest_on_page("<html>another layout: tauri-android-v0.2.99", INSTALLED), None);
    assert_eq!(newest_on_page("<section id=\"release-tauri-android-v0.2.99\">no link</section>", INSTALLED), None);
    // Its files are where the list has them.
    assert_eq!(of_tag("tauri-android-v0.2.78", "arm64", "https://github.com/a/b/releases/download/", 5), Some(offered()));
}

#[test]
fn a_prerelease_and_a_draft_are_not_offered() {
    for mark in ["prerelease", "draft"] {
        let mut marked = release("tauri-android-v0.2.79");
        marked[mark] = json!(true);
        assert_eq!(found(json!([marked])), None, "{mark}");
        // An older real one is.
        assert_eq!(found(json!([marked, release("tauri-android-v0.2.78")])).as_deref(), Some("tauri-android-v0.2.78"));
        // Nor is one that does not say whether it is.
        marked.as_object_mut().unwrap().remove(mark);
        assert_eq!(found(json!([marked])), None, "no {mark}");
    }
}

#[test]
fn the_old_apps_releases_are_not_offered() {
    assert_eq!(found(json!([release("android-v0.2.99"), release("android-v9.0.0-1"), release("ios-v0.2.99")])), None);
}

#[test]
fn a_release_without_this_phones_files_is_passed_over() {
    let mut uploading = release("tauri-android-v0.2.79");
    uploading["assets"].as_array_mut().unwrap().pop();
    let mut elsewhere = release("tauri-android-v0.2.80");
    elsewhere["assets"][0]["browser_download_url"] = json!("http://github.com/x.apk");
    assert_eq!(found(json!([elsewhere, uploading, release("tauri-android-v0.2.78")])).as_deref(), Some("tauri-android-v0.2.78"));
    let list = json!([release("tauri-android-v0.2.78")]).to_string();
    assert_eq!(newest(&list, INSTALLED, "x86_64", DOWNLOADS), Ok(None));
}

#[test]
fn an_answer_that_is_no_list_is_an_error() {
    assert!(newest("<html>", INSTALLED, "arm64", DOWNLOADS).is_err());
    assert!(newest(r#"{"message":"API rate limit exceeded"}"#, INSTALLED, "arm64", DOWNLOADS).is_err());
}

#[test]
fn a_file_with_another_sha256_is_refused() {
    let (release, hash) = (offered(), "ab".repeat(32));
    let sums = |name: &str| format!("{}  other.apk\n{hash}  {name}\n", "cd".repeat(32));
    assert_eq!(wrong_file(&release, &sums(&release.apk), &hash), None);
    assert_eq!(wrong_file(&release, &sums(&format!("*{}", release.apk)), &hash.to_uppercase()), None);
    assert!(wrong_file(&release, &sums(&release.apk), &"cd".repeat(32)).unwrap().contains("SHA-256 is another"));
    assert!(wrong_file(&release, &sums("another.apk"), &hash).unwrap().contains("does not name"));
    assert!(wrong_file(&release, "", "").is_some());
}

#[test]
fn only_this_app_newer_and_signed_with_the_same_key_goes_to_the_installer() {
    let release = offered();
    let app = |name: &str, code: i64, signers: &[&str]| Package { name: name.into(), code, signers: signers.iter().map(|s| s.to_string()).collect() };
    let installed = app("net.brawlonline.tauri", INSTALLED, &["mine"]);
    let refused = |package: Package| wrong_package(&release, &installed, Some(&package));
    assert_eq!(refused(app("net.brawlonline.tauri", 27_800, &["mine"])), None);
    for signers in [&["other"][..], &[], &["mine", "other"]] {
        assert!(refused(app("net.brawlonline.tauri", 27_800, signers)).unwrap().contains("another key"), "{signers:?}");
    }
    assert!(refused(app("net.brawlonline.emissary", 27_800, &["mine"])).unwrap().contains("another app"));
    // A release whose file is not of its version would be offered again after every install.
    assert!(refused(app("net.brawlonline.tauri", 27_700, &["mine"])).unwrap().contains("version 27700"));
    assert!(wrong_package(&release, &installed, None).is_some());
    let newer = app("net.brawlonline.tauri", 27_900, &["mine"]);
    assert!(wrong_package(&release, &newer, Some(&app("net.brawlonline.tauri", 27_800, &["mine"]))).unwrap().contains("not newer"));
}

#[test]
fn a_package_is_three_lines() {
    let package = Package::parse("net.brawlonline.tauri\n27700\naa,bb").unwrap();
    assert_eq!((package.name.as_str(), package.code, package.signers.len()), ("net.brawlonline.tauri", 27_700, 2));
    assert_eq!(Package::parse("a\n1\n").unwrap().signers, Vec::<String>::new());
    assert_eq!(Package::parse(""), None);
    assert_eq!(Package::parse("a\nb\nc"), None);
}
