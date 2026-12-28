//! The three built-in clients over the fixture systems: the design's table (section 3.1).

mod support;

use ppo_engines::backends::{default_registry, dolphin_variant};
use ppo_engines::{Arch, Build, Os, SystemInfo};
use support::*;

/// [emissary, dragoon, dolphin] on `system`: "yes", or the reason.
fn answers(system: &SystemInfo) -> Vec<String> {
    let statuses = default_registry().statuses(system);
    assert_eq!(statuses.iter().map(|s| s.id).collect::<Vec<_>>(), ["emissary", "dragoon", "dolphin"]);
    statuses.iter().map(|s| s.usable.reason().unwrap_or("yes").to_owned()).collect()
}

#[test]
fn the_whole_table() {
    let jit = |name: &str| format!("{name} needs JIT, which iOS doesn't allow.");
    assert_eq!(answers(&ios()), ["yes".to_owned(), jit("Dragoon"), jit("Dolphin")]);
    assert_eq!(answers(&android()), ["yes", "yes", "yes"]);
    assert_eq!(answers(&linux()), ["yes", "yes", "yes"]);
    assert_eq!(answers(&windows()), ["yes", "yes", "yes"]);
    assert_eq!(answers(&macos()), ["yes", "Dragoon isn't available for macOS.", "yes"]);
}

#[test]
fn dragoon_runs_on_no_arm64_system_but_android_where_it_needs_no_jit() {
    let dragoon = default_registry().get("dragoon").unwrap().clone();
    for (os, why) in [
        (Os::Ios, "Dragoon isn't available for iOS."),
        (Os::MacOs, "Dragoon isn't available for macOS."),
        (Os::Linux, "Dragoon isn't available for Linux on arm64 processors."),
        (Os::Windows, "Dragoon isn't available for Windows on arm64 processors."),
    ] {
        let system = SystemInfo { jit: true, ..system(os, "14", Arch::Arm64) };
        assert_eq!(dragoon.check(&system).reason(), Some(why), "{os}");
    }
    let android = |version| SystemInfo { jit: false, ..system(Os::Android, version, Arch::Arm64) };
    assert!(dragoon.check(&android("11")).is_yes());
    assert_eq!(dragoon.check(&android("10")).reason(), Some("Dragoon needs Android 11 or newer."));
}

#[test]
fn dragoon_needs_a_linux_or_windows_pc_with_x86_64_v3() {
    let dragoon = default_registry().get("dragoon").unwrap().clone();
    assert!(dragoon.check(&linux()).is_yes());
    assert!(dragoon.check(&windows()).is_yes());
    assert_eq!(dragoon.check(&linux_without_v3()).reason(), Some("Dragoon needs a newer processor: this one lacks FMA, AVX2."));
    assert_eq!(dragoon.check(&android_emulator()).reason(), Some("Dragoon isn't available for Android on x86-64 processors."));
    assert_eq!(dragoon.check(&system(Os::MacOs, "15", Arch::X86_64)).reason(), Some("Dragoon isn't available for macOS."));
    let no_jit = SystemInfo { jit: false, ..linux() };
    assert_eq!(dragoon.check(&no_jit).reason(), Some("Dragoon needs JIT, which Linux doesn't allow."));
}

#[test]
fn emissary_needs_v3_on_x86_64_and_a_new_enough_ios_and_android() {
    let emissary = default_registry().get("emissary").unwrap().clone();
    assert_eq!(emissary.check(&linux_without_v3()).reason(), Some("Emissary needs a newer processor: this one lacks FMA, AVX2."));
    assert_eq!(emissary.check(&android_emulator()).reason(), Some("Emissary needs a newer processor: this one lacks AVX, AVX2."));
    assert!(emissary.check(&system(Os::Ios, "15.0", Arch::Arm64)).is_yes());
    assert_eq!(emissary.check(&system(Os::Ios, "14.8", Arch::Arm64)).reason(), Some("Emissary needs iOS 15 or newer."));
    assert_eq!(emissary.check(&system(Os::Android, "7.1", Arch::Arm64)).reason(), Some("Emissary needs Android 8 or newer."));
    // With no JIT of its own to ask for, it still runs where JIT is refused.
    assert!(emissary.check(&SystemInfo { jit: false, ..linux() }).is_yes());
}

#[test]
fn dolphin_needs_jit_and_a_build_but_not_x86_64_v3() {
    let dolphin = default_registry().get("dolphin").unwrap().clone();
    assert!(dolphin.check(&linux_without_v3()).is_yes());
    assert_eq!(dolphin.check(&system(Os::Other, "1", Arch::X86_64)).reason(), Some("Dolphin isn't available for this system."));
    assert_eq!(dolphin.check(&system(Os::Android, "7", Arch::Arm64)).reason(), Some("Dolphin needs Android 8 or newer."));
    assert_eq!(dolphin.check(&system(Os::Ios, "18", Arch::Arm64)).reason(), Some("Dolphin needs JIT, which iOS doesn't allow."));
}

#[test]
fn a_dolphin_variant_is_the_same_check_over_its_own_builds() {
    const BUILDS: &[Build] = &[Build { os: Os::Android, arch: Arch::Arm64, min_os: Some((13, 0)) }];
    let variant = dolphin_variant("dolphin-android", "Dolphin (Android)", BUILDS);
    let mut registry = default_registry();
    registry.register(std::sync::Arc::new(variant)).unwrap();
    let variant = registry.get("dolphin-android").unwrap();
    assert!(variant.check(&android()).is_yes());
    assert_eq!(variant.check(&system(Os::Android, "12", Arch::Arm64)).reason(), Some("Dolphin (Android) needs Android 13 or newer."));
    assert_eq!(variant.check(&linux()).reason(), Some("Dolphin (Android) doesn't run on this device's processor (x86-64)."));
}

#[test]
fn versions_are_checked_against_the_registry() {
    let registry = default_registry();
    assert!(registry.check_version(&installed("emissary", "0.2.77"), &android()).is_yes());
    assert!(registry.check_version(&installed("dragoon", "0.1.0"), &android()).is_yes());
}
