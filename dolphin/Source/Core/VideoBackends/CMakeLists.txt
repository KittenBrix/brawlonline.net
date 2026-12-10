add_subdirectory(OGL)
add_subdirectory(Null)
add_subdirectory(Software)

if(WIN32)
  add_subdirectory(D3DCommon)
  add_subdirectory(D3D)
  add_subdirectory(D3D12)
endif()

if(APPLE AND NOT CMAKE_SYSTEM_NAME STREQUAL "iOS")
  # MTLUtil.h uses AppKit (NSScreen) for display queries; no AppKit on iOS. Vulkan (via MoltenVK) is iOS's video
  # backend instead - it already builds clean, so this is left as a native-Metal-API backend for macOS only
  # rather than porting its NSScreen bits to iOS's UIScreen.
  add_subdirectory(Metal)
endif()

if(ENABLE_VULKAN)
  add_subdirectory(Vulkan)
endif()
