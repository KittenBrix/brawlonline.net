// DolphinBridge.h - Dolphin's config surface for the iOS app, the iOS twin of
// Source/Android/jni/Config/NativeConfig.cpp (JNI, for org.dolphinemu...NativeConfig): a plain C API instead of
// JNI's jstring/jobject marshaling, since Swift calls C/C++ directly through a bridging header, no JVM involved.
//
// Scope matches NativeConfig.cpp exactly (the same Config::Layer/Config::Location system, Source/Core/Common/
// Config/Config.h): get/set a setting in one of Dolphin's config files (Dolphin/SYSCONF/GFX/Logger/WiimoteNew/
// GameSettingsOnly/RetroAchievements), at one of its layers (base, local-game, active, current-run). "Config
// screens" means a native UI (today: the launcher's WKWebView, matching the Android pattern of a UI outside
// Dolphin's own Qt/wx frontends) reading and writing these through here - not Dolphin's own DolphinQt screens,
// which are not built for iOS at all (ENABLE_QT=OFF).
#pragma once

// Dolphin builds everything with -fvisibility=hidden (CMakeLists.txt: VISIBILITY_HIDDEN) so that nothing leaks
// out of core/common/etc's static libraries by accident; this bridge's whole point is to be the one thing that
// *does* leak out, as the shared library Swift links against, so every function below is explicitly marked
// default-visibility instead - same role as Android's JNIEXPORT macro (which expands to the same attribute).
#if defined(__GNUC__) || defined(__clang__)
#define DOLPHIN_BRIDGE_EXPORT __attribute__((visibility("default")))
#else
#define DOLPHIN_BRIDGE_EXPORT
#endif

#ifdef __cplusplus
extern "C"
{
#endif

  // Starts Dolphin's config system (Config::Init from UICommon, loads the base layer from disk) and points its
  // data/user directories at the app's sandbox. Call once before any other DolphinBridge_* function.
  // user_directory: the app's writable Documents-equivalent folder (docs/ios.md: Application Support, not
  // Documents, so the Files app does not show it) - Dolphin's "User" folder (Config/, GC/, Wii/, StateSaves/...).
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_Init(const char* user_directory);

  // file: "Dolphin" | "SYSCONF" | "GFX" | "Logger" | "WiimoteNew" | "GameSettingsOnly" | "RetroAchievements"
  //       (Config::System, see GetLocation in DolphinBridge.cpp - matches NativeConfig.cpp's GetLocation exactly)
  // layer: 0 = base-or-current, 1 = base, 2 = local-game, 3 = active, 4 = current-run (Config::LayerType, same
  //        numbering as NativeConfig.cpp's LAYER_* constants, so a future UI's values mean the same thing on
  //        both platforms)
  //
  // Returned strings are owned by the bridge (a static buffer per call, like Android's GetJString/ToJString
  // round-trip): valid until the next DolphinBridge_GetString call on the calling thread. Copy before reentering.
  DOLPHIN_BRIDGE_EXPORT const char* DolphinBridge_GetString(int layer, const char* file, const char* section,
                                                             const char* key, const char* default_value);
  DOLPHIN_BRIDGE_EXPORT int DolphinBridge_GetBool(int layer, const char* file, const char* section,
                                                   const char* key, int default_value);
  DOLPHIN_BRIDGE_EXPORT int DolphinBridge_GetInt(int layer, const char* file, const char* section,
                                                  const char* key, int default_value);
  DOLPHIN_BRIDGE_EXPORT float DolphinBridge_GetFloat(int layer, const char* file, const char* section,
                                                      const char* key, float default_value);

  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_SetString(int layer, const char* file, const char* section,
                                                      const char* key, const char* value);
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_SetBool(int layer, const char* file, const char* section,
                                                    const char* key, int value);
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_SetInt(int layer, const char* file, const char* section,
                                                   const char* key, int value);
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_SetFloat(int layer, const char* file, const char* section,
                                                     const char* key, float value);

  // Whether `key` has a value at `layer` at all (NativeConfig.cpp's exists), and whether some layer above Base
  // currently overrides it (isOverridden) - a settings screen uses these to show "this is set by the current
  // game" the way Dolphin's own Qt frontend does.
  DOLPHIN_BRIDGE_EXPORT int DolphinBridge_Exists(int layer, const char* file, const char* section,
                                                  const char* key);
  DOLPHIN_BRIDGE_EXPORT int DolphinBridge_IsOverridden(const char* file, const char* section, const char* key);
  DOLPHIN_BRIDGE_EXPORT int DolphinBridge_DeleteKey(int layer, const char* file, const char* section,
                                                     const char* key);

  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_Save(int layer);

  // Per-game settings (GameSettingsOnly/LocalGame layers): load/unload the current game's INI before/after
  // reading its overrides, as NativeConfig.cpp's loadGameInis/unloadGameInis do around a game session.
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_LoadGameInis(const char* game_id, int revision);
  DOLPHIN_BRIDGE_EXPORT void DolphinBridge_UnloadGameInis(void);

  // The video backends actually compiled into this build (VideoBackendBase::GetAvailableBackends(), the same
  // list DolphinQt's graphics backend dropdown and Android's GraphicsBackendStringSetting build from) - comma-
  // separated Config::MAIN_GFX_BACKEND values ("OGL,Vulkan,Software Renderer,Null" on iOS; Metal is macOS-only).
  // None of these names contain a comma, so a plain split is enough; same string-ownership rule as GetString.
  DOLPHIN_BRIDGE_EXPORT const char* DolphinBridge_GetAvailableBackends(void);

#ifdef __cplusplus
}
#endif
