// EmissaryRecomp behind the launcher's C interface for game clients (engine-abi/ppo_engine.h), so
// EmissaryRecomp itself needs no change. It goes through EmissaryGlue.swift, not straight to
// EmissaryBridge.h: a start also shows the touch controls and ends the menus' input, and an exit
// hides the game's window.
//
// The engine finds its data folder and its files by itself (~/Library/Application Support/WiiCompiled
// and the app's bundle): the caller makes that folder a link to data_dir before a start.
#include <pthread.h>
#include <stdbool.h>
#include <stddef.h>
#include <TargetConditionals.h>

#include "../../../../../engine-abi/ppo_engine.h"

// EmissaryGlue.swift
bool ppo_ios_engine_start(void *scene, bool touch, void (*on_exit)(int32_t code));
bool ppo_ios_engine_stop(void);
bool ppo_ios_engine_running(void);
int32_t ppo_ios_engine_probe_disc(const char *image);

// The session's exit report. Main thread only: a start is refused elsewhere, and the glue reports there.
static void (*exit_to)(int32_t code, void *user);
static void *exit_user;

static void exited(int32_t code) {
    void (*to)(int32_t, void *) = exit_to;
    void *user = exit_user;
    // First: the launcher may start the next game from it.
    exit_to = NULL;
    exit_user = NULL;
    if (to) to(code, user);
}

static int32_t start(const ppo_engine_start_args *args) {
    if (!args || args->size < sizeof *args || !args->surface || !args->on_exit) return PPO_ENGINE_FAILED;
    if (!pthread_main_np()) return PPO_ENGINE_FAILED;
    if (exit_to || ppo_ios_engine_running()) return PPO_ENGINE_BUSY;
    exit_to = args->on_exit;
    exit_user = args->user;
    if (ppo_ios_engine_start(args->surface, (args->flags & PPO_ENGINE_TOUCH) != 0, exited)) return PPO_ENGINE_STARTED;
    exit_to = NULL;
    exit_user = NULL;
#if TARGET_OS_SIMULATOR
    return PPO_ENGINE_UNAVAILABLE;  // EmissaryBridgeSimulator.c
#else
    return PPO_ENGINE_FAILED;
#endif
}

static int32_t stop(void) { return ppo_ios_engine_stop(); }

static int32_t running(void) { return ppo_ios_engine_running(); }

// EmissaryRecomp writes its log to files in the data folder (Logs) only.
static void set_log(void (*log)(int32_t level, const char *line, void *user), void *user) {
    (void)log;
    (void)user;
}

static const ppo_engine_info *info(void) {
    // Its release and core version are in the app's build (libEmissaryRecomp.json, android.lock), not in the library.
    static const ppo_engine_info it = {sizeof it, "emissary", NULL, NULL};
    return &it;
}

PPO_ENGINE_EXPORT const ppo_engine_api *ppo_engine_emissary(void) {
    static const ppo_engine_api api = {
        PPO_ENGINE_ABI, sizeof api, info, start, stop, running, set_log, ppo_ios_engine_probe_disc, NULL,
    };
    return &api;
}
