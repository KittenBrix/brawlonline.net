import UIKit
import UniformTypeIdentifiers

/// The launcher's open dialog on iOS (app/src/dialog.rs): the system's document picker. A chosen file
/// is copied into the app's Documents/Imported (the Files app shows it there), so the launcher keeps
/// reaching it by its path, as it does a file on a computer; a chosen folder is used where it is,
/// with its security-scoped access held for as long as the app runs, and kept as a bookmark that the
/// next start opens again (ppo_ios_restore_folder_access): the settings keep only its path.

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

    func cancel() {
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
        rememberFolder(url)
        return url.path
    }
}

/// The folders picked in place, by path: their bookmarks, which give a later start the access again.
private var pickedFolders: URL? {
    FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first?
        .appendingPathComponent("picked-folders.plist")
}

private func readPickedFolders() -> [String: Data] {
    guard let file = pickedFolders else { return [:] }
    return (NSDictionary(contentsOf: file) as? [String: Data]) ?? [:]
}

private func writePickedFolders(_ all: [String: Data]) {
    guard let file = pickedFolders else { return }
    try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    (all as NSDictionary).write(to: file, atomically: true)
}

private func rememberFolder(_ url: URL) {
    guard let bookmark = try? url.bookmarkData(options: [], includingResourceValuesForKeys: nil, relativeTo: nil) else {
        NSLog("FilePicker: no bookmark for %@: it is reachable until the app quits", url.path)
        return
    }
    var all = readPickedFolders()
    all[url.path] = bookmark
    writePickedFolders(all)
}

/// At the app's start (app/src/mobile/ios/emissary.rs set_up_process): the folders picked in earlier runs
/// reachable again. A bookmark that no longer resolves is dropped; a stale one is made again.
@_cdecl("ppo_ios_restore_folder_access")
public func ppoIosRestoreFolderAccess() {
    var all = readPickedFolders()
    var changed = false
    for (path, bookmark) in all {
        var stale = false
        guard let url = try? URL(resolvingBookmarkData: bookmark, options: [], relativeTo: nil, bookmarkDataIsStale: &stale) else {
            NSLog("FilePicker: the folder %@ is no longer reachable", path)
            all[path] = nil
            changed = true
            continue
        }
        _ = url.startAccessingSecurityScopedResource()
        if stale, let fresh = try? url.bookmarkData(options: [], includingResourceValuesForKeys: nil, relativeTo: nil) {
            all[path] = fresh
            changed = true
        }
    }
    if changed { writePickedFolders(all) }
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
        guard activePicker == nil else {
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
        // Answered (cancelled) when it can't be shown: the launcher waits for its answer.
        presentWhenFree(attempts: 20, cancel: { delegate.cancel() }) { _ in picker }
    }
}
