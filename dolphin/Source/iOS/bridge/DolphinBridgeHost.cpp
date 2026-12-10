// DolphinBridgeHost.cpp - implements Core/Host.h's Host_* functions, the hooks core.a calls back into the
// frontend through (Source/Android/jni/MainAndroid.cpp provides the same set for Android, via JNI calls back into
// Java; DolphinQt's MainWindow/Host.cpp provides them via Qt signals). Needed to link core.a at all, regardless
// of whether a game is ever booted - config screens alone pull in these symbols transitively.
//
// This bridge is config-only for now (docs/ios.md): no render window, no running core, so most of these are
// no-ops or fixed answers, same as Android's stubs for the pieces it doesn't wire up either (TAS input, Discord
// presence, GBA host). Revisit Host_Message/Host_RequestRenderWindowSize/Host_RendererHasFocus once a real game
// view exists.

#include "Core/Host.h"

#include <memory>
#include <string>
#include <vector>

std::vector<std::string> Host_GetPreferredLocales()
{
  return {};
}

bool Host_UIBlocksControllerState()
{
  return false;
}

bool Host_RendererHasFocus()
{
  return true;
}

bool Host_RendererHasFullFocus()
{
  return true;
}

bool Host_RendererIsFullscreen()
{
  return false;
}

bool Host_TASInputHasFocus()
{
  return false;
}

void Host_Message(HostMessageID id)
{
}

void Host_PPCSymbolsChanged()
{
}

void Host_PPCBreakpointsChanged()
{
}

void Host_RequestRenderWindowSize(int width, int height)
{
}

void Host_UpdateDisasmDialog()
{
}

void Host_JitCacheInvalidation()
{
}

void Host_JitProfileDataWiped()
{
}

void Host_UpdateTitle(const std::string& title)
{
}

void Host_YieldToUI()
{
}

void Host_TitleChanged()
{
}

void Host_UpdateDiscordClientID(const std::string& client_id)
{
}

bool Host_UpdateDiscordPresenceRaw(const std::string& details, const std::string& state,
                                    const std::string& large_image_key,
                                    const std::string& large_image_text,
                                    const std::string& small_image_key,
                                    const std::string& small_image_text,
                                    const int64_t start_timestamp, const int64_t end_timestamp,
                                    const int party_size, const int party_max)
{
  return false;
}

std::unique_ptr<GBAHostInterface> Host_CreateGBAHost(std::weak_ptr<HW::GBA::Core> core)
{
  return nullptr;
}
