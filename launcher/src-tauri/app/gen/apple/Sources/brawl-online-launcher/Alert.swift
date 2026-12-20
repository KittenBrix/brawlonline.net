import UIKit

/// The launcher's message boxes (app/src/host/message_box.rs, Electron's dialog.showMessageBox) as a
/// UIAlertController over the launcher: the question's buttons in their order, `cancelIndex`'s as
/// the alert's cancel button. `done` gets the index of the button pressed, once, on the main thread.
public typealias AlertCallback = @convention(c) (UnsafeMutableRawPointer?, Int32) -> Void

@_cdecl("ppo_ios_alert")
public func ppoIosAlert(_ title: UnsafePointer<CChar>, _ message: UnsafePointer<CChar>, _ buttons: UnsafePointer<CChar>,
                        _ cancelIndex: Int32, _ context: UnsafeMutableRawPointer?, _ done: @escaping AlertCallback) {
    let heading = String(cString: title)
    let text = String(cString: message)
    // One label a line: a label has no line break. Every one keeps its place (the answer is its index).
    let text0 = String(cString: buttons)
    let labels = text0.isEmpty ? [] : text0.split(separator: "\n", omittingEmptySubsequences: false)
        .map { $0.isEmpty ? " " : String($0) }
    var answered = false
    let answer = { (index: Int32) in
        guard !answered else { return }
        answered = true
        done(context, index)
    }
    DispatchQueue.main.async {
        presentWhenFree(attempts: 20, cancel: { answer(cancelIndex) }) { presenter in
        let alert = UIAlertController(title: heading.isEmpty ? nil : heading, message: text, preferredStyle: .alert)
        if labels.isEmpty {
            alert.addAction(UIAlertAction(title: "OK", style: .default) { _ in answer(0) })
        }
        for (index, label) in labels.enumerated() {
            // An alert has one cancel button at most: `cancelIndex`'s, when it is one of these.
            let style: UIAlertAction.Style = Int32(index) == cancelIndex ? .cancel : .default
            alert.addAction(UIAlertAction(title: label, style: style) { _ in answer(Int32(index)) })
        }
        return alert
        }
    }
}

/// Shows what `make` builds over the launcher once nothing is being shown or taken away there (UIKit refuses a
/// presentation meanwhile, with only a log line), trying again a moment later; `cancel` when it can't: what
/// waits for the answer is answered either way.
func presentWhenFree(attempts: Int, cancel: @escaping () -> Void, _ make: @escaping (UIViewController) -> UIViewController) {
    guard let presenter = alertPresenter() else {
        cancel()
        return
    }
    if presenter.isBeingPresented || presenter.isBeingDismissed || presenter.transitionCoordinator != nil {
        guard attempts > 0 else {
            cancel()
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { presentWhenFree(attempts: attempts - 1, cancel: cancel, make) }
        return
    }
    let shown = make(presenter)
    // Refused, it never shows: then its completion never runs. (Shown and answered within the second is no refusal.)
    var presented = false
    presenter.present(shown, animated: true) { presented = true }
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
        if !presented && shown.presentingViewController == nil { cancel() }
    }
}

/// Over the launcher's own window, never the game's: a game's window leaves the scene when the game ends
/// (EmissaryGlue.swift), and what it showed goes with it, unanswered.
func alertPresenter() -> UIViewController? {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let launcher = scenes.flatMap(\.windows).filter {
        $0.rootViewController.map { NSStringFromClass(type(of: $0)) } != "SDL_uikitviewcontroller"
    }
    let window = launcher.first { $0.isKeyWindow } ?? launcher.first
    var top = window?.rootViewController
    while let presented = top?.presentedViewController { top = presented }
    return top
}
