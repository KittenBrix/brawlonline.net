# Dolphin's config surface for the iOS app (docs/ios.md): one consolidated library so the Xcode project links a
# single thing instead of gathering core/common/inputcommon/uicommon's many transitive static libs by hand - the
# iOS twin of Source/Android/jni (which Gradle links into libmain.so the same way, minus JNI).
add_library(dolphinbridge SHARED DolphinBridge.cpp DolphinBridge.h DolphinBridgeHost.cpp)
target_link_libraries(dolphinbridge PRIVATE core common inputcommon uicommon)
target_include_directories(dolphinbridge PRIVATE ${CMAKE_SOURCE_DIR}/Source/Core ${CMAKE_SOURCE_DIR}/Source)
set_target_properties(dolphinbridge PROPERTIES
  FRAMEWORK FALSE
  INSTALL_RPATH "@executable_path/Frameworks"
  BUILD_WITH_INSTALL_RPATH TRUE
)
# -fvisibility=hidden (the project-wide default: see CMakeLists.txt's VISIBILITY_HIDDEN check) doesn't reach every
# symbol in core/common/inputcommon/uicommon - ControllerInterface/SDL's vendored SDL2 copy is pulled in via its
# own FetchContent with default (visible) symbol visibility, so SDL_InitSubSystem/SDL_SetError/etc. leak out of
# this dylib under their real SDL names. Those collide at link time with the emissaryrecomp iOS app's own,
# separate SDL3 engine (also statically linked into the same executable): ld64 prefers a dylib's exported symbol
# over a static archive's, so the app's calls into its own SDL3 silently ran Dolphin's SDL2 instead - built
# without video support, since Dolphin only needs it for controller input - producing a baffling
# "SDL not built with video support" at engine boot. An explicit exported-symbols list is the one guarantee that
# holds regardless of which dependency's own visibility settings drift: only DolphinBridge's own C API leaves
# this dylib, exactly as DolphinBridge.h's own comment about being "the one thing that does leak out" intends.
target_link_options(dolphinbridge PRIVATE "-Wl,-exported_symbols_list,${CMAKE_CURRENT_SOURCE_DIR}/dolphinbridge.exp")
