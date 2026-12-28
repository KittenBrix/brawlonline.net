// Dragoon's table (engine-abi/ppo_engine.h), for app/src/mobile/ios/engine_host.rs: NULL in an app built without it, and in
// the simulator, which its library isn't for. `xcodebuild ... PPO_IOS_DRAGOON=YES` builds it in (project.yml); what a
// released app has is ios.lock's to say (docs/maintaining-the-mobile-apps.md, "Dragoon on iOS").
#include <stddef.h>
#include <TargetConditionals.h>

#include "../../../../../engine-abi/ppo_engine.h"

#if defined(PPO_IOS_DRAGOON_YES) && !TARGET_OS_SIMULATOR
// libppo_engine_dragoon.a (Emissary-Dragoon's tools/ios/build-dragoon-engine.sh)
const ppo_engine_api *ppo_engine_dragoon(void);

const ppo_engine_api *ppo_ios_dragoon(void) { return ppo_engine_dragoon(); }
#else
const ppo_engine_api *ppo_ios_dragoon(void) { return NULL; }
#endif
