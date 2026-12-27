//! The registry over fake clients, fixture systems and several installed versions.

mod support;

use ppo_engines::{Arch, Os, Registry, RegistryError, SystemInfo, Usable};
use std::sync::Arc;
use support::*;

fn registry() -> Registry {
    let mut registry = Registry::new();
    for backend in [native(), desktop(), emulator()] {
        registry.register(Arc::new(backend)).unwrap();
    }
    registry
}

/// Each client's answer on `system`: "yes", or its reason.
fn answers(system: &SystemInfo) -> [String; 3] {
    let statuses = registry().statuses(system);
    assert_eq!(statuses.iter().map(|s| s.id).collect::<Vec<_>>(), ["native", "desktop", "emulator"]);
    let answers: Vec<String> = statuses.iter().map(|s| s.usable.reason().unwrap_or("yes").to_owned()).collect();
    answers.try_into().unwrap()
}

#[test]
fn says_which_clients_each_system_can_use_and_why_not() {
    let no_arm64 = "Desktop doesn't run on this device's processor (arm64).";
    assert_eq!(answers(&ios()), ["yes", no_arm64, "Emulator needs JIT, which iOS doesn't allow."]);
    assert_eq!(answers(&android()), ["yes", no_arm64, "yes"]);
    assert_eq!(
        answers(&android_emulator()),
        [
            "Native needs a newer processor: this one lacks AVX, AVX2.",
            "Desktop isn't available for Android.",
            "Emulator isn't available for Android on x86-64 processors.",
        ]
    );
    assert_eq!(answers(&linux()), ["yes", "yes", "yes"]);
    assert_eq!(
        answers(&linux_without_v3()),
        [
            "Native needs a newer processor: this one lacks FMA, AVX2.",
            "Desktop needs a newer processor: this one lacks FMA, AVX2.",
            "yes",
        ]
    );
    assert_eq!(answers(&windows()), ["yes", "yes", "yes"]);
    assert_eq!(answers(&macos()), ["yes", no_arm64, "Emulator isn't available for macOS."]);
}

#[test]
fn asks_for_the_systems_oldest_version() {
    let native = |os, version| answers(&system(os, version, Arch::Arm64))[0].clone();
    assert_eq!(native(Os::Ios, "16.3.1"), "Native needs iOS 16.4 or newer.");
    assert_eq!(native(Os::Ios, "16.4"), "yes");
    assert_eq!(native(Os::Android, "10"), "Native needs Android 11 or newer.");
    assert_eq!(native(Os::Android, "11"), "yes");
}

#[test]
fn refuses_a_system_and_a_processor_nobody_builds_for() {
    assert_eq!(answers(&system(Os::Other, "1", Arch::X86_64))[0], "Native isn't available for this system.");
    assert_eq!(answers(&system(Os::Linux, "6", Arch::Other))[0], "Native doesn't run on this device's processor (unknown).");
}

/// The installed versions `system` may start, of those given.
fn startable<'a>(system: &SystemInfo, backend: &str, versions: &[&'a str]) -> Vec<&'a str> {
    let registry = registry();
    versions.iter().copied().filter(|v| registry.check_version(&installed(backend, v), system).is_yes()).collect()
}

#[test]
fn takes_the_installed_versions_from_the_minimum_on() {
    let versions = ["1.1.9", "1.2.0-beta.3", "1.2.0", "1.10.0", "2.0.0-beta.1", "2.0.0"];
    assert_eq!(startable(&android(), "native", &versions), ["1.2.0", "1.10.0", "2.0.0-beta.1", "2.0.0"]);
    assert_eq!(startable(&android(), "emulator", &["4.9.9", "5.0.0", "5.1.0"]), ["5.0.0", "5.1.0"]);
    assert_eq!(
        registry().check_version(&installed("native", "1.1.9"), &android()),
        Usable::No("Native 1.1.9 is too old: this launcher needs 1.2.0 or newer.".into())
    );
}

#[test]
fn a_version_can_need_more_than_its_client_does() {
    let android_13 = system(Os::Android, "13", Arch::Arm64);
    assert_eq!(startable(&android_13, "native", &["1.2.0", "1.10.0", "2.0.0"]), ["1.2.0", "1.10.0"]);
    assert_eq!(
        registry().check_version(&installed("native", "2.0.0"), &android_13).reason(),
        Some("Native 2.0.0 needs Android 14 or newer.")
    );
}

#[test]
fn no_version_of_an_unusable_client_starts_and_the_systems_reason_is_given() {
    assert!(startable(&ios(), "emulator", &["4.0.0", "5.0.0", "6.0.0"]).is_empty());
    assert_eq!(
        registry().check_version(&installed("emulator", "4.0.0"), &ios()).reason(),
        Some("Emulator needs JIT, which iOS doesn't allow.")
    );
}

#[test]
fn refuses_a_version_of_a_client_it_does_not_know() {
    assert_eq!(
        registry().check_version(&installed("future", "1.0.0"), &linux()).reason(),
        Some("This version of the launcher doesn't know the game client \"future\".")
    );
}

#[test]
fn finds_a_client_by_its_id_and_keeps_ids_unique() {
    let mut registry = registry();
    assert_eq!(registry.get("desktop").map(|b| b.name()), Some("Desktop"));
    assert!(registry.get("Desktop").is_none());
    assert_eq!(registry.register(Arc::new(native())), Err(RegistryError::Duplicate("native")));
    assert_eq!(registry.backends().count(), 3);
}
