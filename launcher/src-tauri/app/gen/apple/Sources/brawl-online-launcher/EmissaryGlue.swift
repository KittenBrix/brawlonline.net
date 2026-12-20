import UIKit

/// The Rust launcher's calls into EmissaryRecomp, built into this app (app/src/mobile/emissary.rs):
/// the iOS twin of starting the game's program. The engine runs on a thread of its own and draws in
/// a window of its own in the launcher's scene; when it ends, that window is hidden and the
/// launcher's page shows again.

/// Rust's exit callback for the session that runs.
private var onExit: (@convention(c) (Int32) -> Void)?

/// Starts the game in `scene` (a UIWindowScene), with the touch controls over it when `touch`.
/// false: one runs already, or there is no engine (the simulator).
@_cdecl("ppo_ios_engine_start")
public func ppoIosEngineStart(_ scene: UnsafeMutableRawPointer, _ touch: Bool,
                              _ exit: @escaping @convention(c) (Int32) -> Void) -> Bool {
    // Also while the last session's end is still on its way here (its thread done, ppoIosEngineExited not yet
    // run): that end must hide its own window and answer its own caller, not this start's.
    if EmissaryBridge_IsRunning() || onExit != nil { return false }
    let windowScene = Unmanaged<UIWindowScene>.fromOpaque(scene).takeUnretainedValue()
    onExit = exit
    guard EmissaryBridge_Start(scene, { code in
        DispatchQueue.main.async { ppoIosEngineExited(Int32(code)) }
    }) else {
        onExit = nil
        return false
    }
    // A replay or a spectated game (no `touch`): the overlay's Menu button only, to open the game's menu and quit.
    DispatchQueue.main.async { TouchControls.attach(to: windowScene, menuOnly: !touch) }
    return true
}

/// Ends the game that runs (the launcher closing it). false: none runs.
@_cdecl("ppo_ios_engine_stop")
public func ppoIosEngineStop() -> Bool {
    guard EmissaryBridge_IsRunning() else { return false }
    EmissaryBridge_Stop()
    return true
}

/// A game runs: its thread has not ended its session.
@_cdecl("ppo_ios_engine_running")
public func ppoIosEngineRunning() -> Bool {
    EmissaryBridge_IsRunning()
}

/// Whether the engine reads the disc image at `path` in place: `--probe-disc`'s exit code.
@_cdecl("ppo_ios_engine_probe_disc")
public func ppoIosEngineProbeDisc(_ path: UnsafePointer<CChar>) -> Int32 {
    Int32(EmissaryBridge_ProbeDisc(path))
}

/// The session ended (the player closed the game, or it crashed), on the main thread.
private func ppoIosEngineExited(_ code: Int32) {
    NSLog("EmissaryRecomp: the game ended (exit code %d)", code)
    TouchControls.detach()
    // The engine's window stays (its thread is parked, not unwound): hidden, the launcher under it shows again.
    for scene in UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }) {
        for window in scene.windows
        where window.rootViewController.map({ NSStringFromClass(type(of: $0)) }) == "SDL_uikitviewcontroller" {
            window.isHidden = true
            window.windowScene = nil  // out of the scene's list: the next session's window is the one the controls fit
        }
    }
    let exit = onExit
    onExit = nil
    exit?(code)
}
