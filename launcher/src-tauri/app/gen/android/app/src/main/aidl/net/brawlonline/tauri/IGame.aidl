package net.brawlonline.tauri;

/** What the launcher's process asks of the game's (EngineActivity.kt). */
interface IGame {
    oneway void stop();
}
