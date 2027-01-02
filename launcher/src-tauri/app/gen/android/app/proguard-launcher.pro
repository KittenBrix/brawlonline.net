# What only the Rust side calls (app/src/mobile/android/java.rs; rustls-platform-verifier's README).
-keep class net.brawlonline.tauri.Native { *; }
-keep class net.brawlonline.tauri.KeyStorage { public static *; }
-keep class net.brawlonline.tauri.EngineHost { public static *; }
-keep class net.brawlonline.tauri.Alert { public static *; }
-keep class net.brawlonline.tauri.FilePicker { public static *; }
-keep class net.brawlonline.tauri.Links { public static *; }
-keep class net.brawlonline.tauri.AppUpdate { public static *; }
-keep class net.brawlonline.tauri.OldAppImport { public static *; }
-keep class net.brawlonline.tauri.Phone { public static *; }
-keep class net.brawlonline.tauri.EngineProcess { public static *; }
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
-keep class net.brawlonline.tauri.EngineProbe { public static *; }
# What Emissary's library calls and defines (scripts/stage-sdl.sh).
-keep class org.libsdl.app.** { *; }
-keep class net.brawlonline.emissary.TouchControls { *; }
