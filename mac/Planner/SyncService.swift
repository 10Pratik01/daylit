import Foundation
import Security
import WidgetKit
#if os(iOS)
import UIKit
#endif

/// Syncs the active environment with the web hub (SPEC "Sync API"). Token lives in the Keychain.
/// The hosted backend. Set PlannerHubURL in project.yml; PLANNER_HUB_URL overrides it for development.
enum Hub {
    nonisolated(unsafe) static var override: String?   // tests
    static var url: String {
        override ?? ProcessInfo.processInfo.environment["PLANNER_HUB_URL"]
            ?? Bundle.main.object(forInfoDictionaryKey: "PlannerHubURL") as? String
            ?? "https://YOUR-PLANNER.vercel.app"
    }
}

@MainActor
final class SyncService {
    unowned let model: AppModel
    private var timer: Timer?
    private var pending: Task<Void, Never>?
    private var running = false
    /// Local edits not yet pushed. When false, the timer only asks the hub whether anything changed.
    private var dirty = true
    var token: () -> String? = { Keychain.token }   // swapped in tests
    var storeToken: (String?) -> Void = { Keychain.token = $0 }
    var session = URLSession.shared

    init(model: AppModel) { self.model = model }

    func start() {
        // Offline-first: edits are saved locally at once; this retries every 30 s until the hub is reachable.
        timer = Timer.scheduledTimer(withTimeInterval: 60, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.tick() }
        }
        syncNow()
    }

    /// Every minute: push if there are local edits, otherwise one cheap version check and a sync only when the hub changed.
    func tick() {
        guard model.device.syncEnabled, !running else { return }
        if dirty { syncNow(); return }
        guard let t = token(), let base = try? Self.validBase(Hub.url) else { return }
        let env = model.device.env, since = model.device.version
        Task { [model] in
            guard let r = try? await call(base, "api/v1/changes?env=\(env)&since=\(since)", method: "GET", token: t) else { return }
            if r["changed"] as? Bool == true, model.device.env == env { syncNow() }
        }
    }

    /// Debounced after local edits.
    func changed() {
        dirty = true
        pending?.cancel()
        pending = Task { [weak self] in
            try? await Task.sleep(for: .seconds(2))
            guard !Task.isCancelled else { return }
            self?.syncNow()
        }
    }

    func syncNow() {
        let dev = model.device
        guard dev.syncEnabled, !running else { return }
        let base: URL
        do { base = try Self.validBase(Hub.url) } catch { model.syncStatus = error.localizedDescription; return }
        guard let token = token(), !token.isEmpty else { model.syncStatus = "Sign in to sync"; return }
        running = true
        dirty = false
        model.syncStatus = "Syncing…"
        let env = dev.env
        let body: [String: Any]
        do {
            let doc = try JSONSerialization.jsonObject(with: model.data.encoded())
            body = ["env": env, "deviceId": dev.deviceId, "platform": Self.platform, "data": doc]
        } catch { running = false; model.syncStatus = "Could not encode data"; return }

        var req = URLRequest(url: base.appendingPathComponent("api/v1/sync"))
        req.httpMethod = "POST"
        req.timeoutInterval = 20
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        req.httpBody = try? JSONSerialization.data(withJSONObject: body)

        Task { [model] in   // keep the model alive for the whole request
            defer { running = false }
            do {
                let (respData, resp) = try await session.data(for: req)
                let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
                guard code == 200 else {
                    dirty = true
                    model.syncStatus = code == 401 ? "Signed out on the website — sign in again" : "Server error \(code) — will retry"
                    return
                }
                guard let root = try JSONSerialization.jsonObject(with: respData) as? [String: Any],
                      let doc = root["data"],
                      let remote = try? PlannerData.load(from: JSONSerialization.data(withJSONObject: doc)) else {
                    model.syncStatus = "Unexpected server reply"; return
                }
                // The user may have switched environment while the request was in flight.
                guard model.device.env == env else { return }
                let merged = Merge.data(model.data, remote)
                if merged != model.data { model.data = merged; model.saveNowWithoutSync() }
                let name = (root["account"] as? [String: Any])?["displayName"] as? String
                let version = (root["version"] as? NSNumber)?.int64Value
                model.updateDevice { d in
                    d.lastSync = nowMs()
                    if let version { d.version = version }
                    if let name { d.displayName = name }
                }
                model.syncStatus = "Synced"
            } catch {
                dirty = true
                model.syncStatus = "Offline — will retry"
            }
        }
    }
}

// MARK: - Account

struct HubError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

extension SyncService {
    /// https only, except for a hub running on this Mac.
    static func validBase(_ raw: String) throws -> URL {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let base = URL(string: text), let scheme = base.scheme, ["http", "https"].contains(scheme), base.host() != nil else {
            throw HubError(message: "Add the website address, like https://your-planner.vercel.app")
        }
        if (base.host() ?? "").lowercased().hasPrefix("your-planner") { throw HubError(message: "This build has no Daylit website address yet (set PlannerHubURL in project.yml).") }
        if scheme == "http", !["localhost", "127.0.0.1"].contains(base.host() ?? "") { throw HubError(message: "Use https for remote servers") }
        return base
    }

    private func call(_ base: URL, _ path: String, method: String = "POST", body: [String: Any]? = nil, token: String? = nil) async throws -> [String: Any] {
        var req = URLRequest(url: URL(string: path, relativeTo: base.absoluteString.hasSuffix("/") ? base : base.appendingPathComponent(""))!.absoluteURL)
        req.httpMethod = method
        req.timeoutInterval = 20
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        if let token { req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if let body, method != "GET" { req.httpBody = try JSONSerialization.data(withJSONObject: body) }
        let data: Data, resp: URLResponse
        do { (data, resp) = try await session.data(for: req) } catch { throw HubError(message: "Can't reach the website. Check the address and your connection.") }
        let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
        let json = (try? JSONSerialization.jsonObject(with: data) as? [String: Any]) ?? [:]
        guard code == 200 else { throw HubError(message: json["error"] as? String ?? "Server error \(code)") }
        return json
    }

    #if os(iOS)
    static let platform = "ios"
    #else
    static let platform = "mac"
    #endif

    /// Username + password → a device token for this Mac. Turns sync on.
    func signIn(username: String, password: String) async throws {
        let base = try Self.validBase(Hub.url)
        #if os(iOS)
        let host = UIDevice.current.name
        #else
        let host = Host.current().localizedName ?? "Mac"
        #endif
        let r = try await call(base, "api/v1/login", body: ["username": username.trimmingCharacters(in: .whitespaces), "password": password, "platform": Self.platform, "deviceName": host])
        guard let t = r["token"] as? String, !t.isEmpty else { throw HubError(message: "Unexpected server reply") }
        storeToken(t)
        model.updateDevice { d in
            d.serverURL = base.absoluteString
            d.syncEnabled = true
            d.username = r["username"] as? String ?? username
            d.displayName = r["displayName"] as? String ?? username
        }
        syncNow()
    }

    /// Revokes this Mac's token on the hub (best effort) and forgets it. Local data stays.
    func signOut() {
        if let t = token(), let base = try? Self.validBase(Hub.url) {
            Task { _ = try? await call(base, "api/v1/logout", token: t) }
        }
        storeToken(nil)
        model.updateDevice { $0.syncEnabled = false; $0.username = ""; $0.displayName = "" }
        model.syncStatus = ""
    }

    /// Account name: free text, shared by every device signed in to this account.
    func setAccountName(_ name: String) async throws {
        guard let t = token() else { throw HubError(message: "Sign in first") }
        let r = try await call(try Self.validBase(Hub.url), "api/v1/account", method: "PUT", body: ["displayName": name], token: t)
        model.updateDevice { $0.displayName = r["displayName"] as? String ?? name }
    }
}

// MARK: - Assistant (the user's own Claude or Gemini key, stored encrypted on the hub; SPEC "Assistant")

struct AssistantStatus: Equatable { var enabled: Bool; var hasKey: Bool; var provider: String?; var model: String? }
struct AIModel: Identifiable, Hashable {
    let id: String, name: String, free: Bool, preview: Bool
    var label: String { name + (free ? " · free tier" : preview ? " · preview" : "") }
    init(_ d: [String: Any]) { id = d["id"] as? String ?? ""; name = d["name"] as? String ?? id; free = d["free"] as? Bool ?? false; preview = d["preview"] as? Bool ?? false }
}
enum AIProvider { static func name(_ p: String?) -> String { p == "gemini" ? "Gemini" : p == "anthropic" ? "Claude" : "AI" } }

extension SyncService {
    func assistantStatus() async throws -> AssistantStatus {
        guard let t = token() else { throw HubError(message: "Sign in to use the assistant") }
        let r = try await call(try Self.validBase(Hub.url), "api/v1/assistant", method: "GET", token: t)
        return AssistantStatus(enabled: r["enabled"] as? Bool ?? false, hasKey: r["hasKey"] as? Bool ?? false, provider: r["provider"] as? String, model: r["model"] as? String)
    }
    /// Saves (or with nil removes) the key. Returns the models the key can use.
    @discardableResult
    func saveAssistantKey(_ key: String?, provider: String = "gemini") async throws -> (status: AssistantStatus, models: [AIModel]) {
        guard let t = token() else { throw HubError(message: "Sign in to use the assistant") }
        let r = try await call(try Self.validBase(Hub.url), "api/v1/assistant/key", method: key == nil ? "DELETE" : "PUT",
                               body: key.map { ["apiKey": $0, "provider": provider] }, token: t)
        let models = (r["models"] as? [[String: Any]] ?? []).map(AIModel.init)
        return (AssistantStatus(enabled: true, hasKey: r["hasKey"] as? Bool ?? false, provider: r["provider"] as? String, model: r["model"] as? String), models)
    }
    func assistantModels() async throws -> [AIModel] {
        guard let t = token() else { throw HubError(message: "Sign in to use the assistant") }
        let r = try await call(try Self.validBase(Hub.url), "api/v1/assistant/models", method: "GET", token: t)
        return (r["models"] as? [[String: Any]] ?? []).map(AIModel.init)
    }
    func setAssistantModel(_ id: String) async throws {
        guard let t = token() else { throw HubError(message: "Sign in to use the assistant") }
        _ = try await call(try Self.validBase(Hub.url), "api/v1/assistant/model", method: "PUT", body: ["model": id], token: t)
    }
    /// One chat turn; merges the assistant's planner changes straight away.
    func ask(_ history: [(role: String, text: String)]) async throws -> String {
        guard let t = token() else { throw HubError(message: "Sign in to use the assistant") }
        let env = model.device.env
        let r = try await call(try Self.validBase(Hub.url), "api/v1/assistant/chat",
                               body: ["env": env, "today": model.today, "messages": history.map { ["role": $0.role, "text": $0.text] }], token: t)
        if r["changed"] as? Bool == true, let doc = r["data"], model.device.env == env,
           let remote = try? PlannerData.load(from: JSONSerialization.data(withJSONObject: doc)) {
            let merged = Merge.data(model.data, remote)
            if merged != model.data { model.data = merged; model.saveNowWithoutSync() }
            if let v = (r["version"] as? NSNumber)?.int64Value { model.updateDevice { $0.version = v } }
        }
        return r["reply"] as? String ?? ""
    }
}

extension AppModel {
    func saveNowWithoutSync() {
        let merged = Store.save(data, env: device.env)
        if merged != data { data = merged }
        refreshWidgets()
    }
}

enum Keychain {
    private static let service = "app.planner.sync"
    private static let account = "token"

    static var token: String? {
        get {
            let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                                    kSecAttrAccount as String: account, kSecReturnData as String: true]
            var out: CFTypeRef?
            guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
            return String(data: d, encoding: .utf8)
        }
        set {
            let q: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
                                    kSecAttrAccount as String: account]
            SecItemDelete(q as CFDictionary)
            guard let v = newValue, !v.isEmpty else { return }
            var add = q
            add[kSecValueData as String] = Data(v.utf8)
            add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
            SecItemAdd(add as CFDictionary, nil)
        }
    }
}
