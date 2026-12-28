import UIKit

/// The Rust launcher's calls into EmissaryRecomp, built into this app (EmissaryEngineAbi.c, for app/src/mobile/ios/engine_host.rs):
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
    // The game reads the controllers itself from here (EmissaryBridge_Start ends the menus' input too).
    pauseMenuInput()
    guard EmissaryBridge_Start(scene, { code in
        DispatchQueue.main.async { ppoIosEngineExited(Int32(code)) }
    }) else {
        onExit = nil
        resumeMenuInput()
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
    resumeMenuInput()
}

// MARK: - The launcher's controller mode

/// The controllers for the launcher's menus while no game runs, read by EmissaryRecomp itself (aurora's PADRead:
/// the GameCube adapter, every pad SDL knows, the player's mappings) and handed to Rust (app/src/mobile/ios/menu_input.rs)
/// whenever they change, as the page's `ppo-gamecube-adapter` event's JSON.
private var menuInputChanged: (@convention(c) (UnsafePointer<CChar>) -> Void)?
private var menuInputTimer: Timer?
private var menuInputLast = ""
private var menuInputSentAt = Date.distantPast

/// The engine's user folder (point_engine_data's link, app/src/mobile/ios/engine_host.rs): the mappings the player saved.
private let engineUserFolder = NSHomeDirectory() + "/Library/Application Support/WiiCompiled"

@_cdecl("ppo_ios_menu_input_start")
public func ppoIosMenuInputStart(_ onChange: @escaping @convention(c) (UnsafePointer<CChar>) -> Void) {
    DispatchQueue.main.async {
        menuInputChanged = onChange
        resumeMenuInput()
    }
}

@_cdecl("ppo_ios_menu_input_stop")
public func ppoIosMenuInputStop() {
    DispatchQueue.main.async {
        pauseMenuInput()
        menuInputChanged = nil
    }
}

/// On (the launcher shows, no game runs), polled at the page's frame rate.
private func resumeMenuInput() {
    guard menuInputChanged != nil, menuInputTimer == nil, onExit == nil, !EmissaryBridge_IsRunning() else { return }
    EmissaryBridge_MenuInputBegin(engineUserFolder)
    let timer = Timer(timeInterval: 1.0 / 60.0, repeats: true) { _ in readMenuInput() }
    RunLoop.main.add(timer, forMode: .common)  // also while the page scrolls
    menuInputTimer = timer
}

/// Off (a game starts): SDL's input is the game's. The page hears no controller until the game is over.
private func pauseMenuInput() {
    guard let timer = menuInputTimer else { return }
    timer.invalidate()
    menuInputTimer = nil
    EmissaryBridge_MenuInputEnd()
    send(#"{"ports":[],"connected":false,"kind":"standard","source":"emissary"}"#)
}

private func readMenuInput() {
    var buffer = [CChar](repeating: 0, count: 2048)
    guard EmissaryBridge_MenuInputRead(&buffer, Int32(buffer.count)) > 0 else { return }
    send(String(cString: buffer))
}

/// Each change, and the same state again every second: a page that loads (or reloads) later hears it too.
private func send(_ json: String) {
    guard let changed = menuInputChanged,
          json != menuInputLast || Date().timeIntervalSince(menuInputSentAt) >= 1 else { return }
    menuInputLast = json
    menuInputSentAt = Date()
    json.withCString { changed($0) }
}

