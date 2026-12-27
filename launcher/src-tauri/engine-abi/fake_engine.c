/* A game client that plays nothing, for tests of ppo_engine.h's callers: crates/engine_abi's on a
 * computer, and the Android app's on an emulator. Build it as a library:
 *
 *   cc -std=c11 -shared -fPIC -fvisibility=hidden -pthread fake_engine.c -o libfake_engine.so
 *
 * For Android add -landroid: it then fills its screen with a colour that changes slowly.
 *
 * -DFAKE_ENGINE_VERSION='"2.0.0"' and -DFAKE_ENGINE_CORE='"0.2.77"' make another version of it;
 * -DFAKE_ENGINE_ABI=99 one the launcher doesn't know.
 *
 * What a game does is read from <data_dir>/launch.env at its start:
 *   FAKE_ENGINE=run      runs until stop, then exits with 0 (the default)
 *   FAKE_ENGINE=exit:7   exits with 7 by itself
 *   FAKE_ENGINE=crash    ends the process
 *   FAKE_ENGINE=hang     runs for good, also after stop
 *   FAKE_ENGINE_MS=200   how long before exit and crash (default 0) */
#include "ppo_engine.h"

#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifdef __ANDROID__
#include <android/native_window.h>
#endif

#ifndef FAKE_ENGINE_ABI
#define FAKE_ENGINE_ABI PPO_ENGINE_ABI
#endif
#ifndef FAKE_ENGINE_VERSION
#define FAKE_ENGINE_VERSION "1.0.0"
#endif
#ifndef FAKE_ENGINE_CORE
#define FAKE_ENGINE_CORE "0.0.0"
#endif

typedef struct {
  void (*on_exit)(int32_t code, void *user);
  void *user;
  char does[32];
  long ms;
} game;

static atomic_bool running;
static atomic_bool stopping;

/* Held while a line is handed over, so that none comes after set_log took the callback away. */
static pthread_mutex_t log_lock = PTHREAD_MUTEX_INITIALIZER;
static void (*log_to)(int32_t level, const char *line, void *user);
static void *log_user;

static void say(int32_t level, const char *line) {
  pthread_mutex_lock(&log_lock);
  if (log_to) log_to(level, line, log_user);
  pthread_mutex_unlock(&log_lock);
}

static void set_log(void (*log)(int32_t level, const char *line, void *user), void *user) {
  pthread_mutex_lock(&log_lock);
  log_to = log;
  log_user = user;
  pthread_mutex_unlock(&log_lock);
}

/* Held while something is drawn, so that the screen is let go of when set_surface returns. */
static pthread_mutex_t surface_lock = PTHREAD_MUTEX_INITIALIZER;
static void *surface;

static void set_surface(void *to) {
  pthread_mutex_lock(&surface_lock);
  surface = to;
  pthread_mutex_unlock(&surface_lock);
}

static void sleep_ms(long ms) {
  struct timespec time = {ms / 1000, (ms % 1000) * 1000000L};
  nanosleep(&time, NULL);
}

/* 0, or -1 when there is no launch.env. */
static int read_launch_env(const char *data_dir, game *g) {
  char path[4096], line[4096];
  if (snprintf(path, sizeof path, "%s/launch.env", data_dir) >= (int)sizeof path) return -1;
  FILE *file = fopen(path, "r");
  if (!file) return -1;
  while (fgets(line, sizeof line, file)) {
    line[strcspn(line, "\r\n")] = 0;
    if (!strncmp(line, "FAKE_ENGINE=", 12)) snprintf(g->does, sizeof g->does, "%s", line + 12);
    if (!strncmp(line, "FAKE_ENGINE_MS=", 15)) g->ms = strtol(line + 15, NULL, 10);
  }
  fclose(file);
  return 0;
}

/* A small picture, which the system stretches: between green and blue, once every 4 seconds. */
static void draw(long ms) {
#ifdef __ANDROID__
  ANativeWindow_Buffer to;
  pthread_mutex_lock(&surface_lock);
  if (!surface || ANativeWindow_setBuffersGeometry(surface, 32, 32, WINDOW_FORMAT_RGBA_8888) || ANativeWindow_lock(surface, &to, NULL)) {
    pthread_mutex_unlock(&surface_lock);
    return;
  }
  long wave = ms % 4000 < 2000 ? ms % 2000 : 2000 - ms % 2000;
  uint32_t blue = (uint32_t)(60 + wave * 180 / 2000), green = 300 - blue;
  for (int32_t y = 0; y < to.height; y++)
    for (int32_t x = 0; x < to.width; x++) ((uint32_t *)to.bits)[y * to.stride + x] = 0xff000000u | blue << 16 | green << 8 | 20;
  ANativeWindow_unlockAndPost(surface);
  pthread_mutex_unlock(&surface_lock);
#else
  (void)ms;
#endif
}

static void *play(void *arg) {
  game g = *(game *)arg;
  free(arg);
  int32_t code = 0;
  int hang = !strcmp(g.does, "hang");
  int runs = hang || !strcmp(g.does, "run");
  for (long ms = 0; (runs || ms < g.ms) && (hang || !atomic_load(&stopping)); ms += 5) {
    if (ms % 50 == 0) draw(ms);
    sleep_ms(5);
  }
  if (!atomic_load(&stopping)) {
    if (!strcmp(g.does, "crash")) {
      say(0, "the game crashes");
      abort();
    }
    if (!strncmp(g.does, "exit:", 5)) code = (int32_t)strtol(g.does + 5, NULL, 10);
  }
  say(2, "the game ended");
  /* First: the launcher may start the next game from on_exit. */
  atomic_store(&running, 0);
  g.on_exit(code, g.user);
  return NULL;
}

static int32_t start(const ppo_engine_start_args *args) {
  if (!args || args->size < sizeof *args || !args->data_dir || !args->on_exit) return PPO_ENGINE_FAILED;
  bool idle = 0;
  if (!atomic_compare_exchange_strong(&running, &idle, 1)) return PPO_ENGINE_BUSY;
  atomic_store(&stopping, 0);
  game *g = calloc(1, sizeof *g);
  if (g) {
    g->on_exit = args->on_exit;
    g->user = args->user;
    set_surface(args->surface);
    strcpy(g->does, "run");
    pthread_t thread;
    if (!read_launch_env(args->data_dir, g)) {
      say(2, args->flags & PPO_ENGINE_TOUCH ? "a game starts, with touch controls" : "a game starts");
      if (!pthread_create(&thread, NULL, play, g)) {
        pthread_detach(thread);
        return PPO_ENGINE_STARTED;
      }
    }
    free(g);
  }
  atomic_store(&running, 0);
  return PPO_ENGINE_FAILED;
}

static int32_t stop(void) {
  if (!atomic_load(&running)) return 0;
  atomic_store(&stopping, 1);
  return 1;
}

static int32_t is_running(void) { return atomic_load(&running); }

/* It "reads" any file that opens. */
static int32_t probe_disc(const char *image) {
  FILE *file = image ? fopen(image, "rb") : NULL;
  if (!file) return 4;
  fclose(file);
  return 0;
}

static const ppo_engine_info *info(void) {
  static const ppo_engine_info it = {sizeof it, "fake", FAKE_ENGINE_VERSION, FAKE_ENGINE_CORE};
  return &it;
}

PPO_ENGINE_EXPORT const ppo_engine_api *ppo_engine_get(void) {
  static const ppo_engine_api api = {
      FAKE_ENGINE_ABI, sizeof api, info, start, stop, is_running, set_log, probe_disc, set_surface,
  };
  return &api;
}
