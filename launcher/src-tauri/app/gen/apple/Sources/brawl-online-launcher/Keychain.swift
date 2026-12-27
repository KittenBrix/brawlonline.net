import CryptoKit
import Foundation
import Security

/// Seals the stored sign-ins with an AES-256 key that is kept in the Keychain (app/src/mobile/ios/key_storage.rs): the
/// iOS twin of Android's KeyStorage.kt. Sealed: the 12-byte nonce, then AES-GCM's text and tag. The key stays on this
/// device (no backup or iCloud has it). Nothing here logs a key or a text, only the system's error codes.
private enum SessionsKey {
    private static let lock = NSLock()
    private static var kept: SymmetricKey?

    private static let item: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "net.brawlonline.launcher.sessions",
        kSecAttrAccount as String: "key",
    ]

    /// nil: the Keychain can't be used now. A key that is there is never replaced, whatever is wrong with it: what it
    /// sealed may be readable again later.
    static func get() -> SymmetricKey? {
        lock.lock()
        defer { lock.unlock() }
        if let kept { return kept }
        var (status, key) = read()
        if status == errSecItemNotFound {
            status = make()
            // (Read back, so nothing is sealed with a key that was not kept. Another one may have been first.)
            if status == errSecSuccess || status == errSecDuplicateItem { (status, key) = read() }
        }
        if key == nil { NSLog("Keychain: no key for the sign-ins (status %d)", Int(status)) }
        kept = key
        return key
    }

    private static func read() -> (OSStatus, SymmetricKey?) {
        var query = item
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        guard status == errSecSuccess, let data = found as? Data, data.count == 32 else { return (status, nil) }
        return (status, SymmetricKey(data: data))
    }

    private static func make() -> OSStatus {
        var new = item
        new[kSecValueData as String] = SymmetricKey(size: .bits256).withUnsafeBytes { Data($0) }
        new[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        return SecItemAdd(new as CFDictionary, nil)
    }
}

/// Hears the result, within the call.
public typealias SealedCallback = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Void

private func answer(_ result: Data, _ context: UnsafeMutableRawPointer?, _ done: SealedCallback) {
    result.withUnsafeBytes { done(context, $0.bindMemory(to: UInt8.self).baseAddress, $0.count) }
}

@_cdecl("ppo_ios_sessions_key_available")
public func ppoIosSessionsKeyAvailable() -> Bool {
    SessionsKey.get() != nil
}

@_cdecl("ppo_ios_sessions_seal")
public func ppoIosSessionsSeal(_ bytes: UnsafePointer<UInt8>, _ length: Int, _ context: UnsafeMutableRawPointer?,
                               _ done: SealedCallback) {
    guard let key = SessionsKey.get(),
          let sealed = try? AES.GCM.seal(Data(bytes: bytes, count: length), using: key).combined else { return }
    answer(sealed, context, done)
}

@_cdecl("ppo_ios_sessions_open")
public func ppoIosSessionsOpen(_ bytes: UnsafePointer<UInt8>, _ length: Int, _ context: UnsafeMutableRawPointer?,
                               _ done: SealedCallback) {
    guard let key = SessionsKey.get(),
          let box = try? AES.GCM.SealedBox(combined: Data(bytes: bytes, count: length)),
          let plain = try? AES.GCM.open(box, using: key) else { return }
    answer(plain, context, done)
}
