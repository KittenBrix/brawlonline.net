package net.brawlonline.tauri;

import net.brawlonline.tauri.IGame;

/** What the game's process tells the launcher's (EngineService.kt). */
interface ILauncher {
    /** The first call. playing: again, to a launcher that was started anew. false: this game is not wanted (any more). */
    boolean attach(String session, IGame game, boolean playing);
    /** The game is on its way (null), or why it isn't: the process then ends. */
    void started(String error);
    /** The game ended by itself or by stop, and the process ends now. */
    void ended(int code);
}
