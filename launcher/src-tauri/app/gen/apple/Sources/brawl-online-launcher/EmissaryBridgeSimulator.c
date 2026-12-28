// The simulator has no EmissaryRecomp (its Metal device lacks the Apple GPU family SDL needs on
// iOS, and libEmissaryRecomp.a is built for devices only): these stand in for EmissaryBridge.h so
// the launcher builds and runs there, and Play says the game needs a device.
#include <TargetConditionals.h>

#if TARGET_OS_SIMULATOR
#include "EmissaryBridge.h"

bool EmissaryBridge_Start(void* window_scene, EmissaryBridge_ExitCallback on_exit) {
    (void)window_scene;
    (void)on_exit;
    return false;
}

bool EmissaryBridge_IsRunning(void) { return false; }

void EmissaryBridge_Stop(void) {}

void EmissaryBridge_SetTouchEnabled(bool enabled) { (void)enabled; }

bool EmissaryBridge_TouchSelected(void) { return false; }

void EmissaryBridge_SetTouchPad(int buttons, int stickX, int stickY, int substickX, int substickY, int triggerLeft,
                                int triggerRight) {
    (void)buttons; (void)stickX; (void)stickY; (void)substickX; (void)substickY; (void)triggerLeft; (void)triggerRight;
}

void EmissaryBridge_MenuInputBegin(const char* user_path) { (void)user_path; }

int EmissaryBridge_MenuInputRead(char* json, int capacity) { (void)json; (void)capacity; return 0; }

void EmissaryBridge_MenuInputEnd(void) {}

// SDL, which TouchControls.swift reaches by name (SDL is linked into the engine on a device).
bool SDL_PushEvent(void* event) { (void)event; return false; }
void** SDL_GetWindows(int* count) { if (count) *count = 0; return 0; }
unsigned int SDL_GetWindowID(void* window) { (void)window; return 0; }
unsigned int SDL_GetWindowProperties(void* window) { (void)window; return 0; }
void* SDL_GetPointerProperty(unsigned int props, const char* name, void* default_value) {
    (void)props; (void)name;
    return default_value;
}
void SDL_free(void* memory) { (void)memory; }

// A plain image is taken as readable (the launcher's own check has already accepted it).
int EmissaryBridge_ProbeDisc(const char* image_path) { return image_path ? 0 : 4; }
#endif
