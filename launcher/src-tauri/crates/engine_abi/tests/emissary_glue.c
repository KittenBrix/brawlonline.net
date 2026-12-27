/* EmissaryGlue.swift's functions for emissary_shim.rs, which sets and reads the variables. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define SEEN __attribute__((visibility("default")))

SEEN int glue_main = 1, glue_refuses, glue_running, glue_scene, glue_touch;
static void (*on_exit)(int32_t code);

int glue_main_thread(void) { return glue_main; }

bool ppo_ios_engine_start(void *scene, bool touch, void (*exit)(int32_t code)) {
  if (glue_refuses) return false;
  glue_scene = (int)(intptr_t)scene;
  glue_touch = touch;
  glue_running = 1;
  on_exit = exit;
  return true;
}

SEEN void glue_end(int32_t code) {
  glue_running = 0;
  on_exit(code);
}

bool ppo_ios_engine_stop(void) { return glue_running; }
bool ppo_ios_engine_running(void) { return glue_running; }
int32_t ppo_ios_engine_probe_disc(const char *image) { return image[0] ? 0 : 2; }
