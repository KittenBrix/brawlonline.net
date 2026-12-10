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
