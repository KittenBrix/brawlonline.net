package net.brawlonline.tauri;

/** What the launcher's process asks of the probe's (EngineProbe.kt). */
interface IProbe {
    /** The client's own exit code for the question: 0, it reads the disc image. */
    int probeDisc(String library, String image);
}
