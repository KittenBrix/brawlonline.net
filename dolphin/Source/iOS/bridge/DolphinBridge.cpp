// DolphinBridge.cpp - see DolphinBridge.h. The iOS twin of Source/Android/jni/Config/NativeConfig.cpp and (for
// Init) the config/directory setup in Source/Android/jni/MainAndroid.cpp's Java_..._SurfaceCreated path, minus
// JNI's jstring/jobject marshaling: Swift calls these directly through a bridging header.

#include "iOS/bridge/DolphinBridge.h"

#include <string>

#include "Common/Assert.h"
#include "Common/Config/Config.h"
#include "Common/FileUtil.h"
#include "Common/WindowSystemInfo.h"
#include "Core/ConfigLoaders/GameConfigLoader.h"
#include "Core/ConfigLoaders/IsSettingSaveable.h"
#include "UICommon/UICommon.h"
#include "VideoCommon/VideoBackendBase.h"

namespace
{
constexpr int LAYER_BASE_OR_CURRENT = 0;
constexpr int LAYER_BASE = 1;
constexpr int LAYER_LOCAL_GAME = 2;
constexpr int LAYER_ACTIVE = 3;
constexpr int LAYER_CURRENT = 4;

Config::Location GetLocation(const char* file, const char* section, const char* key)
{
  const std::string decoded_file = file;

  Config::System system;
  if (decoded_file == "Dolphin")
    system = Config::System::Main;
  else if (decoded_file == "SYSCONF")
    system = Config::System::SYSCONF;
  else if (decoded_file == "GFX")
    system = Config::System::GFX;
  else if (decoded_file == "Logger")
    system = Config::System::Logger;
  else if (decoded_file == "WiimoteNew")
    system = Config::System::WiiPad;
  else if (decoded_file == "GameSettingsOnly")
    system = Config::System::GameSettingsOnly;
  else if (decoded_file == "RetroAchievements")
    system = Config::System::Achievements;
  else
  {
    ASSERT(false);
    return {};
  }

  return Config::Location{system, section, key};
}

std::shared_ptr<Config::Layer> GetLayer(int layer, const Config::Location& location)
{
  Config::LayerType layer_type;
  switch (layer)
  {
  case LAYER_BASE_OR_CURRENT:
    layer_type = Config::GetActiveLayerForConfig(location) == Config::LayerType::Base ?
                     Config::LayerType::Base :
                     Config::LayerType::CurrentRun;
    break;
  case LAYER_BASE:
    layer_type = Config::LayerType::Base;
    break;
  case LAYER_LOCAL_GAME:
    layer_type = Config::LayerType::LocalGame;
    break;
  case LAYER_ACTIVE:
    layer_type = Config::GetActiveLayerForConfig(location);
    break;
  case LAYER_CURRENT:
    layer_type = Config::LayerType::CurrentRun;
    break;
  default:
    ASSERT(false);
    return nullptr;
  }
  return Config::GetLayer(layer_type);
}

template <typename T>
T Get(int layer, const Config::Location& location, T default_value)
{
  return GetLayer(layer, location)->Get<T>(location).value_or(default_value);
}

template <typename T>
void Set(int layer, const Config::Location& location, T value)
{
  GetLayer(layer, location)->Set(location, value);
  Config::OnConfigChanged();
}

// One static buffer per calling thread, like Android's GetJString/ToJString round-trip through the JVM - the
// caller (Swift, through the bridging header) copies it into a String immediately, the normal C-string pattern.
thread_local std::string g_string_result;
}  // namespace

extern "C"
{

  void DolphinBridge_Init(const char* user_directory)
  {
    UICommon::SetUserDirectory(user_directory);
    UICommon::CreateDirectories();
    UICommon::Init();
    // Headless: no render surface yet (docs/ios.md step 2 - config first, a game's view comes with the launcher
    // bridge's next milestone). InitControllers still sets up SDL's gamepad backend (ControllerInterface/SDL).
    UICommon::InitControllers(WindowSystemInfo(WindowSystemType::Headless, nullptr, nullptr, nullptr));
  }

  const char* DolphinBridge_GetString(int layer, const char* file, const char* section, const char* key,
                                       const char* default_value)
  {
    g_string_result = Get(layer, GetLocation(file, section, key), std::string(default_value));
    return g_string_result.c_str();
  }

  int DolphinBridge_GetBool(int layer, const char* file, const char* section, const char* key, int default_value)
  {
    return Get(layer, GetLocation(file, section, key), default_value != 0) ? 1 : 0;
  }

  int DolphinBridge_GetInt(int layer, const char* file, const char* section, const char* key, int default_value)
  {
    return Get(layer, GetLocation(file, section, key), default_value);
  }

  float DolphinBridge_GetFloat(int layer, const char* file, const char* section, const char* key,
                                float default_value)
  {
    return Get(layer, GetLocation(file, section, key), default_value);
  }

  void DolphinBridge_SetString(int layer, const char* file, const char* section, const char* key,
                                const char* value)
  {
    Set(layer, GetLocation(file, section, key), std::string(value));
  }

  void DolphinBridge_SetBool(int layer, const char* file, const char* section, const char* key, int value)
  {
    Set(layer, GetLocation(file, section, key), value != 0);
  }

  void DolphinBridge_SetInt(int layer, const char* file, const char* section, const char* key, int value)
  {
    Set(layer, GetLocation(file, section, key), value);
  }

  void DolphinBridge_SetFloat(int layer, const char* file, const char* section, const char* key, float value)
  {
    Set(layer, GetLocation(file, section, key), value);
  }

  int DolphinBridge_Exists(int layer, const char* file, const char* section, const char* key)
  {
    const Config::Location location = GetLocation(file, section, key);
    return GetLayer(layer, location)->Exists(location) ? 1 : 0;
  }

  int DolphinBridge_IsOverridden(const char* file, const char* section, const char* key)
  {
    const Config::Location location = GetLocation(file, section, key);
    return Config::GetActiveLayerForConfig(location) != Config::LayerType::Base ? 1 : 0;
  }

  int DolphinBridge_DeleteKey(int layer, const char* file, const char* section, const char* key)
  {
    const Config::Location location = GetLocation(file, section, key);
    const bool had_value = GetLayer(layer, location)->DeleteKey(location);
    if (had_value)
      Config::OnConfigChanged();
    return had_value ? 1 : 0;
  }

  void DolphinBridge_Save(int layer) { GetLayer(layer, {})->Save(); }

  void DolphinBridge_LoadGameInis(const char* game_id, int revision)
  {
    const std::string id = game_id;
    const u16 rev = static_cast<u16>(revision);
    Config::AddLayer(ConfigLoaders::GenerateGlobalGameConfigLoader(id, rev));
    Config::AddLayer(ConfigLoaders::GenerateLocalGameConfigLoader(id, rev));
  }

  void DolphinBridge_UnloadGameInis(void)
  {
    Config::RemoveLayer(Config::LayerType::GlobalGame);
    Config::RemoveLayer(Config::LayerType::LocalGame);
  }

  const char* DolphinBridge_GetAvailableBackends(void)
  {
    g_string_result.clear();
    for (const auto& backend : VideoBackendBase::GetAvailableBackends())
    {
      if (!g_string_result.empty())
        g_string_result += ',';
      g_string_result += backend->GetConfigName();
    }
    return g_string_result.c_str();
  }

}  // extern "C"
