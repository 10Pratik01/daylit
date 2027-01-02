import Foundation

/// Device-local settings (never synced). Shared with the widget through the App Group folder.
struct DeviceSettings: Codable, Equatable {
    enum Mode: String, Codable, CaseIterable { case separate, combined }
    var mode: Mode = .separate
    var syncEnabled = false
    var serverURL = ""
    var deviceId = newId()
    var lastSync: Int64? = nil
    /// Signed-in account (the password is never stored; the device token lives in the Keychain).
    var username = ""
    var displayName = ""
    /// Hub version of this planner at the last sync (for the cheap change check).
    var version: Int64 = 0
    /// This device's own look (not synced). nil = use the shared look in prefs.
    var look: DeviceLook? = nil

    #if os(iOS)
    var env: String { mode == .combined ? "combined" : "ios" }
    #else
    var env: String { mode == .combined ? "combined" : "mac" }
    #endif
}

/// The look fields of Prefs, kept per device when "Use a different look on this device" is on.
struct DeviceLook: Codable, Equatable {
    var themeId = "ember"
    var custom: ThemeColors? = nil
    var glass = 0.06
    var corner = 22.0
    init(_ p: Prefs) { themeId = p.themeId; custom = p.custom; glass = p.glass; corner = p.corner }
    func apply(to p: inout Prefs) { p.themeId = themeId; p.custom = custom; p.glass = glass; p.corner = corner }
}

extension PlannerData {
    /// Prefs as this device draws them: the shared look, or the device's own when it has one.
    func lookPrefs(_ device: DeviceSettings) -> Prefs { var p = prefs; device.look?.apply(to: &p); return p }
}

enum Store {
    /// ~/Library/Application Support/Planner on the *real* home (not the sandbox container), shared by app and widget
    /// through a home-relative sandbox exception. No App Group needed, so unsigned/ad-hoc builds work without prompts.
    /// shortcut: temporary-exception entitlements are fine for direct distribution, not the Mac App Store (use an App Group there).
    static var folder: URL = {
        #if os(iOS)
        // iPhone: the app's own sandbox (widgets would need an App Group, which needs a paid developer team)
        var url = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Planner", isDirectory: true)
        #else
        let home = getpwuid(getuid()).flatMap { String(validatingCString: $0.pointee.pw_dir) } ?? NSHomeDirectory()
        var url = URL(fileURLWithPath: home).appendingPathComponent("Library/Application Support/Planner", isDirectory: true)
        #endif
        // PLANNER_PROFILE=<name> keeps a separate set of files (UI testing without touching real data). Letters/digits only.
        if let p = ProcessInfo.processInfo.environment["PLANNER_PROFILE"], !p.isEmpty, p.allSatisfy({ $0.isLetter || $0.isNumber }) {
            url.appendPathComponent("profiles/\(p)", isDirectory: true)
        }
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }()

    static var deviceURL: URL { folder.appendingPathComponent("device.json") }
    static func dataURL(_ env: String) -> URL { folder.appendingPathComponent("planner-\(env).json") }

    static func loadDevice() -> DeviceSettings {
        guard let d = try? Data(contentsOf: deviceURL),
              let s = Lenient.decode(DeviceSettings.self, from: (try? JSONSerialization.jsonObject(with: d)) ?? [:], defaults: DeviceSettings())
        else {
            let s = DeviceSettings()
            saveDevice(s)
            return s
        }
        return s
    }

    static func saveDevice(_ s: DeviceSettings) {
        if let d = try? JSONEncoder().encode(s) { try? d.write(to: deviceURL, options: .atomic) }
    }

    static func load(env: String) -> PlannerData? {
        guard let d = try? Data(contentsOf: dataURL(env)) else { return nil }
        return try? PlannerData.load(from: d)
    }

    /// Merges with whatever is on disk (another process — the widget — may have written) and saves.
    /// Returns the merged document so the caller can adopt it.
    @discardableResult
    static func save(_ data: PlannerData, env: String) -> PlannerData {
        let url = dataURL(env)
        let coordinator = NSFileCoordinator()
        var result = data
        var err: NSError?
        coordinator.coordinate(writingItemAt: url, options: .forMerging, error: &err) { u in
            if let disk = try? Data(contentsOf: u), let onDisk = try? PlannerData.load(from: disk) {
                result = Merge.data(onDisk, data)
            }
            if let out = try? result.encoded() {
                // Keep one rolling backup so a bad write can be recovered by hand.
                if FileManager.default.fileExists(atPath: u.path) {
                    let bak = u.appendingPathExtension("bak")
                    try? FileManager.default.removeItem(at: bak)
                    try? FileManager.default.copyItem(at: u, to: bak)
                }
                try? out.write(to: u, options: .atomic)
            }
        }
        return result
    }

    /// Read → mutate → write under one coordinated write (used by widget intents).
    static func update(env: String, _ change: (inout PlannerData) -> Void) {
        let url = dataURL(env)
        var err: NSError?
        NSFileCoordinator().coordinate(writingItemAt: url, options: .forMerging, error: &err) { u in
            var d = (try? Data(contentsOf: u)).flatMap { try? PlannerData.load(from: $0) } ?? PlannerData()
            change(&d)
            if let out = try? d.encoded() { try? out.write(to: u, options: .atomic) }
        }
    }
}
