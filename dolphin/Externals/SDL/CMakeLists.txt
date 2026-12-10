set(SDL_SHARED OFF)
set(SDL_STATIC ON)
set(SDL_TEST_LIBRARY OFF)
set(SDL_TESTS OFF)
set(SDL_DISABLE_INSTALL ON)
set(SDL_DISABLE_INSTALL_DOCS ON)
set(SDL_INSTALL_TESTS OFF)
set(SDL_UNIX_CONSOLE_BUILD ON)

set(SDL_AUDIO OFF)
set(SDL_VIDEO OFF)
set(SDL_GPU OFF)
set(SDL_RENDER OFF)
set(SDL_CAMERA OFF)
set(SDL_DIALOG OFF)
set(SDL_TRAY OFF)

if(CCACHE_BIN)
  set(SDL_CCACHE ON)
  set(CCACHE_BINARY ${CCACHE_BIN})
endif()

if(LibUSB_TYPE STREQUAL Bundled)
  set(LibUSB_FOUND TRUE)
  set(SDL_HIDAPI_LIBUSB_SHARED OFF)
endif()

add_subdirectory(SDL)

if (TARGET SDL3)
  dolphin_disable_warnings(SDL3)
endif()
if (TARGET SDL3-static)
  dolphin_disable_warnings(SDL3-static)
endif()

if(CMAKE_SYSTEM_NAME STREQUAL "iOS" AND TARGET SDL3-static)
  # UIApplicationDidBecomeActiveNotification/UIApplicationWillResignActiveNotification (hidapi's BLE HID
  # manager, src/hidapi/ios/hid.m, part of the hidapi joystick driver which is on regardless of SDL_VIDEO) and
  # SDL_IsIPad/SDL_IsAppleTV (see ios_device_idiom.m) both need UIKit.
  find_library(UIKIT_LIBRARY UIKit)
  target_sources(SDL3-static PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/ios_device_idiom.m)
  target_link_libraries(SDL3-static PUBLIC ${UIKIT_LIBRARY})
endif()
