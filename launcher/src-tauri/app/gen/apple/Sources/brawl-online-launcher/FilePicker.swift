import UIKit
import UniformTypeIdentifiers

/// The launcher's open dialog on iOS (app/src/dialog.rs): the system's document picker. A chosen file
/// is copied into the app's Documents/Imported (the Files app shows it there), so the launcher keeps
/// reaching it by its path, as it does a file on a computer; a chosen folder is used where it is,
/// with its security-scoped access held for as long as the app runs.

/// Answers the dialog: the chosen paths, one per line, or null when cancelled.
public typealias PickedCallback = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<CChar>?) -> Void

private final class PickerDelegate: NSObject, UIDocumentPickerDelegate {
    let context: UnsafeMutableRawPointer?
    let done: PickedCallback
    let folders: Bool
    var answered = false

    init(context: UnsafeMutableRawPointer?, done: @escaping PickedCallback, folders: Bool) {
        self.context = context
        self.done = done
        self.folders = folders
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        let paths = folders ? urls.map(useInPlace) : urls.compactMap(importCopy)
        answer(paths.isEmpty ? nil : paths.joined(separator: "\n"))
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        answer(nil)
    }

    private func answer(_ text: String?) {
        guard !answered else { return }
        answered = true
        activePicker = nil
        if let text {
            text.withCString { done(context, $0) }
        } else {
            done(context, nil)
        }
    }

    /// The picker's copy (in tmp) moved into Documents/Imported, replacing one of the same name.
    private func importCopy(_ url: URL) -> String? {
        let fm = FileManager.default
        guard let documents = fm.urls(for: .documentDirectory, in: .userDomainMask).first else { return nil }
        let folder = documents.appendingPathComponent("Imported", isDirectory: true)
        do {
            try fm.createDirectory(at: folder, withIntermediateDirectories: true)
            let target = folder.appendingPathComponent(url.lastPathComponent)
            if fm.fileExists(atPath: target.path) { try fm.removeItem(at: target) }
            try fm.moveItem(at: url, to: target)
            return target.path
        } catch {
            NSLog("FilePicker: could not import %@: %@", url.path, error.localizedDescription)
            return nil
        }
    }

    private func useInPlace(_ url: URL) -> String {
        _ = url.startAccessingSecurityScopedResource()
        return url.path
    }
}

/// The picker on screen (one at a time); it holds its delegate.
private var activePicker: PickerDelegate?

/// Shows the picker over the launcher. `extensions`: the filters' endings, one per line (none: any
/// file). Calls `done` once, on the main thread.
@_cdecl("ppo_ios_pick")
public func ppoIosPick(_ extensions: UnsafePointer<CChar>, _ folders: Bool, _ multiple: Bool,
                       _ context: UnsafeMutableRawPointer?, _ done: @escaping PickedCallback) {
    let endings = String(cString: extensions).split(separator: "\n").map(String.init).filter { !$0.isEmpty && $0 != "*" }
    DispatchQueue.main.async {
        guard activePicker == nil, let presenter = topViewController() else {
            done(context, nil)
            return
        }
        let picker: UIDocumentPickerViewController
        if folders {
            picker = UIDocumentPickerViewController(forOpeningContentTypes: [.folder], asCopy: false)
        } else {
            var types = endings.compactMap { UTType(filenameExtension: $0) }
            if types.isEmpty { types = [.item] }
            picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        }
        picker.allowsMultipleSelection = multiple
        let delegate = PickerDelegate(context: context, done: done, folders: folders)
        picker.delegate = delegate
        activePicker = delegate
        presenter.present(picker, animated: true)
    }
}

private func topViewController() -> UIViewController? {
    let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    let window = scenes.flatMap(\.windows).first { $0.isKeyWindow } ?? scenes.first?.windows.first
    var top = window?.rootViewController
    while let presented = top?.presentedViewController { top = presented }
    return top
}
