/* The launcher's C interface to a game client built into its process (iOS), or into a library loaded
 * in a process of the game's own (Android). docs/mobile-backends.md, section 3.5.
 *
 * The engine exports one function, which returns its table. A library: ppo_engine_get. Static
 * libraries, which can't all export one name: ppo_engine_<backend>.
 *
 * Versions: `abi` is raised when something here changes its meaning or place; an engine with another
 * one is refused. Something new may instead be added at the end of a struct, whose `size` (set by the
 * side that fills it in) then says whether it is there.
 *
 * The Rust side is crates/engine_abi, whose tests compare its structs with these. */
#ifndef PPO_ENGINE_H
#define PPO_ENGINE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PPO_ENGINE_ABI 1

/* ppo_engine_start_args.flags */
#define PPO_ENGINE_TOUCH 1u /* show the touch controls */

/* What start returns. Any other value is a failure too. */
#define PPO_ENGINE_STARTED 0
#define PPO_ENGINE_BUSY 1        /* a game runs, or its on_exit is still to come */
#define PPO_ENGINE_UNAVAILABLE 2 /* never on this device (the iOS simulator) */
#define PPO_ENGINE_FAILED 3

typedef struct {
  uint32_t size;
  const char *id;      /* the backend: "emissary" */
  const char *version; /* NULL: the engine doesn't know, the launcher's manifest does */
  const char *core;    /* as version */
} ppo_engine_info;

typedef struct {
  uint32_t size;
  /* iOS: UIWindowScene*. Android: ANativeWindow*, the game's whole screen, or NULL while it has none;
   * set_surface tells its changes. */
  void *surface;
  const char *data_dir;    /* launch.env is in it */
  const char *runtime_dir; /* the engine's own files; may be NULL */
  uint32_t flags;
  /* Called once after a start that returned 0, however the game ends; never after one that failed.
   * It may come on any thread, but never inside start or stop: the launcher holds locks there which
   * its handling of the exit takes. The next start may be made from it. */
  void (*on_exit)(int32_t code, void *user);
  void *user;
} ppo_engine_start_args;

typedef struct {
  uint32_t abi, size;
  const ppo_engine_info *(*info)(void); /* valid for as long as the engine is loaded */
  /* Returns once the game is on its way, not when it ends. The arguments are only valid during the
   * call. iOS: on the main thread. */
  int32_t (*start)(const ppo_engine_start_args *args);
  /* Asks the game to end and returns without waiting for it; on_exit follows. 0: nothing ran.
   * Any thread. */
  int32_t (*stop)(void);
  int32_t (*running)(void); /* not 0: a game runs. Any thread. */
  /* Where the engine's log lines go, from any thread; NULL: nowhere. An engine that only writes log
   * files of its own ignores it. level: 0 error, 1 warning, 2 info, 3 debug. */
  void (*set_log)(void (*log)(int32_t level, const char *line, void *user), void *user);
  /* Whether the engine reads the disc image in place: 0 yes, else why not (the engine's own code).
   * NULL: it can't say. */
  int32_t (*probe_disc)(const char *image);
  /* Android: the game has another screen from now on (an ANativeWindow*), or none (NULL): the player
   * went elsewhere, and may come back. The engine is done with the one before when it returns. Any
   * thread. NULL: the engine can't change it (iOS never asks). */
  void (*set_surface)(void *surface);
} ppo_engine_api;

typedef const ppo_engine_api *(*ppo_engine_get_fn)(void);

/* The name a loaded library exports its ppo_engine_get_fn under. */
#define PPO_ENGINE_GET "ppo_engine_get"

#if defined(_WIN32)
#define PPO_ENGINE_EXPORT __declspec(dllexport)
#else
#define PPO_ENGINE_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
}
#endif
#endif
