// ios_device_idiom.m - SDL_IsIPad/SDL_IsAppleTV for iOS builds with SDL_VIDEO off.
//
// SDL3's own src/SDL.c declares these extern and calls them from the public SDL_IsTablet()/SDL_IsTV() (see
// SDL_GetSystemTheme-adjacent code around SDL_IsIPad/SDL_IsAppleTV in SDL.c) unconditionally, regardless of
// whether the video subsystem is built - but their only implementation lives in
// src/video/uikit/SDL_uikitvideo.m, which is only compiled when SDL_VIDEO_DRIVER_UIKIT is set (SDL_VIDEO ON).
// Dolphin's iOS bridge builds with SDL_VIDEO OFF (no render window yet, config screens only - docs/ios.md), so
// this is the same two one-line functions, standing in until SDL_VIDEO is turned on for the game-boot milestone
// (at which point this file should be removed in favor of the real uikit video driver).
#import <UIKit/UIKit.h>

bool SDL_IsIPad(void)
{
  return ([UIDevice currentDevice].userInterfaceIdiom == UIUserInterfaceIdiomPad);
}

bool SDL_IsAppleTV(void)
{
  return ([UIDevice currentDevice].userInterfaceIdiom == UIUserInterfaceIdiomTV);
}
