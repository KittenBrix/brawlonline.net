import XCTest

/// Drives the launcher on a real device without a person at the screen: taps by label (native views or the
/// launcher's page in its WKWebView) and records the accessibility tree and screenshots as attachments, read back
/// with `xcrun xcresulttool export attachments`. Not a pass/fail suite; it fails only to say something was not
/// found. Each test launches the app afresh. (A real device's test process does not see this Mac's environment,
/// so what to tap is in the code, not passed in.)
final class LauncherDriveUITests: XCTestCase {
    override func setUpWithError() throws {
        continueAfterFailure = false
    }

    private func shot(_ app: XCUIApplication, _ name: String) {
        let a = XCTAttachment(screenshot: app.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    private func tree(_ app: XCUIApplication, _ name: String) {
        let a = XCTAttachment(string: app.debugDescription)
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    /// The first element whose label is `text` (exact, case ignored), else one whose label contains it.
    private func element(_ app: XCUIApplication, _ text: String, timeout: TimeInterval) -> XCUIElement? {
        let exact = app.descendants(matching: .any).matching(NSPredicate(format: "label ==[c] %@", text)).firstMatch
        if exact.waitForExistence(timeout: timeout) { return exact }
        let part = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS[c] %@", text)).firstMatch
        return part.waitForExistence(timeout: 2) ? part : nil
    }

    /// Launches, waits for the page, taps `label`, and records what follows for `watch` seconds.
    private func tapAndWatch(_ label: String, prefix: String, watch: [TimeInterval]) {
        let app = XCUIApplication()
        app.launch()
        guard let target = element(app, label, timeout: 90) else {
            tree(app, "\(prefix)-tree-no-\(label)")
            shot(app, "\(prefix)-no-\(label)")
            XCTFail("No element labeled '\(label)' within 90 s")
            return
        }
        Thread.sleep(forTimeInterval: 3)
        shot(app, "\(prefix)-0-before")
        tree(app, "\(prefix)-0-tree")
        target.tap()
        var waited: TimeInterval = 0
        for (i, at) in watch.enumerated() {
            Thread.sleep(forTimeInterval: at - waited)
            waited = at
            shot(app, "\(prefix)-\(i + 1)-after-\(Int(at))s")
        }
        tree(app, "\(prefix)-end-tree")
    }

    func testDumpTree() throws {
        let app = XCUIApplication()
        app.launch()
        Thread.sleep(forTimeInterval: 60)
        tree(app, "tree")
        shot(app, "screenshot")
    }

    /// The offline game: the launcher's Launch button.
    func testLaunch() throws {
        tapAndWatch("Launch", prefix: "launch", watch: [5, 15, 30, 60])
    }

    /// An unranked online match: the Unranked button.
    func testUnranked() throws {
        tapAndWatch("Unranked", prefix: "unranked", watch: [5, 15, 30, 60])
    }
}
