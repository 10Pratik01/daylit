import XCTest

@MainActor
final class AppModelTests: XCTestCase {
    var dir: URL!

    override func setUp() async throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent("planner-tests-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        Store.folder = dir
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: dir) }

    func testAddEntryRoutesToPlanOrList() {
        let m = AppModel()
        XCTAssertEqual(m.data.habits.count, 4, "first launch seeds habits")
        m.addEntry("dentist tue 4pm")
        m.addEntry("buy flowers")
        m.addEntry("walk", defaultDate: "2026-12-18", forceItem: true)
        XCTAssertEqual(m.data.items.map(\.title), ["Dentist", "Walk"])
        XCTAssertEqual(m.data.items[1].date, "2026-12-18")
        XCTAssertEqual(m.data.list.map(\.title), ["Buy flowers"])
    }

    func testDeviceLookStaysOnThisDevice() {
        let m = AppModel()
        m.updateLook { $0.themeId = "ocean" }
        XCTAssertEqual(m.data.prefs.themeId, "ocean", "no own look: the shared look changes")
        m.setOwnLook(true)
        m.updateLook { $0.themeId = "forest"; $0.corner = 10 }
        XCTAssertEqual(m.data.prefs.themeId, "ocean", "own look: synced prefs untouched")
        XCTAssertEqual(m.lookPrefs.themeId, "forest")
        XCTAssertEqual(Store.loadDevice().look?.corner, 10, "saved with the device settings")
        m.setOwnLook(false)
        XCTAssertEqual(m.lookPrefs.themeId, "ocean")
    }

    func testToggleBumpsUpdatedAt() throws {
        let m = AppModel()
        m.add(\.items, PlanItem(id: "x", title: "A", date: "2026-12-15", updatedAt: 1))
        m.toggleItem("x", on: "2026-12-15")
        let it = try XCTUnwrap(m.data.items.first)
        XCTAssertEqual(it.doneDates, ["2026-12-15"])
        XCTAssertGreaterThan(it.updatedAt, 1)
        m.toggleItem("x", on: "2026-12-15")
        XCTAssertEqual(m.data.items.first?.doneDates, [])
    }

    func testSaveKeepsWidgetWrites() {
        let m = AppModel()
        m.saveNow()
        // The widget logs water directly to disk…
        Store.update(env: m.device.env) { d in var log = DayLog(id: "2026-12-15"); log.water = 3; log.updatedAt = nowMs() + 10; d.days.append(log) }
        // …while the app adds something in memory and saves.
        m.add(\.list, ListItem(title: "Milk"))
        m.saveNow()
        XCTAssertEqual(m.data.day("2026-12-15").water, 3)
        XCTAssertEqual(Store.load(env: m.device.env)?.list.map(\.title), ["Milk"])
        XCTAssertEqual(Store.load(env: m.device.env)?.day("2026-12-15").water, 3)
    }

    func testModeSwitchUsesSeparateFiles() {
        let m = AppModel()
        m.add(\.list, ListItem(title: "Mac only"))
        m.setMode(.combined)
        XCTAssertEqual(m.device.env, "combined")
        XCTAssertTrue(m.data.list.isEmpty)
        m.add(\.list, ListItem(title: "Shared"))
        m.setMode(.separate)
        XCTAssertEqual(m.data.list.map(\.title), ["Mac only"])
        XCTAssertEqual(Store.load(env: "combined")?.list.map(\.title), ["Shared"])
        XCTAssertEqual(Store.loadDevice().mode, .separate)
    }

    func testReplaceAllOverwritesInsteadOfMerging() {
        let m = AppModel()
        m.add(\.list, ListItem(title: "Old"))
        m.saveNow()
        var backup = PlannerData()
        backup.list = [ListItem(title: "From backup", updatedAt: 1)]
        m.replaceAll(with: backup)
        XCTAssertEqual(m.data.list.map(\.title), ["From backup"])
        XCTAssertEqual(Store.load(env: m.device.env)?.list.map(\.title), ["From backup"])
    }

    func testSyncMergesServerDocument() async throws {
        let m = AppModel()
        m.add(\.list, ListItem(title: "Local"))
        var remote = PlannerData()
        remote.list = [ListItem(title: "From phone", updatedAt: nowMs())]
        MockHub.reply = try JSONSerialization.data(withJSONObject: ["data": JSONSerialization.jsonObject(with: remote.encoded()), "serverTime": 0])
        let cfg = URLSessionConfiguration.ephemeral
        cfg.protocolClasses = [MockHub.self]
        m.sync.session = URLSession(configuration: cfg)
        m.sync.token = { "secret" }
        Hub.override = "https://hub.example"; m.updateDevice { $0.syncEnabled = true }
        m.sync.syncNow()
        for _ in 0..<50 where m.syncStatus != "Synced" { try await Task.sleep(for: .milliseconds(50)) }
        XCTAssertEqual(m.syncStatus, "Synced")
        XCTAssertEqual(Set(m.data.list.map(\.title)), ["Local", "From phone"])
        let req = try XCTUnwrap(MockHub.lastRequest)
        XCTAssertEqual(req.url?.path, "/api/v1/sync")
        XCTAssertEqual(req.value(forHTTPHeaderField: "Authorization"), "Bearer secret")
        let body = try XCTUnwrap(MockHub.lastBody.flatMap { try JSONSerialization.jsonObject(with: $0) as? [String: Any] })
        XCTAssertEqual(body["env"] as? String, "mac")
        XCTAssertEqual(body["platform"] as? String, "mac")
    }

    func testFolderWatcherPicksUpOutsideWrites() async throws {
        let m = AppModel()
        m.saveNow()
        try await Task.sleep(for: .milliseconds(1200))          // past the "own write" guard
        // Another process (the widget) writes water = 5 directly to the file.
        Store.update(env: m.device.env) { d in var log = DayLog(id: "2026-12-15"); log.water = 5; log.updatedAt = nowMs(); d.days.append(log) }
        for _ in 0..<40 where m.data.day("2026-12-15").water != 5 { try await Task.sleep(for: .milliseconds(50)) }
        XCTAssertEqual(m.data.day("2026-12-15").water, 5, "debounced folder watcher reloads the file")
    }

    func testMoveAndUndo() {
        let m = AppModel()
        m.add(\.items, PlanItem(id: "e", title: "Call", date: "2026-12-15", time: 600, updatedAt: 1))
        m.moveItem("e", from: "2026-12-15", to: "2026-12-17", minutes: 900)
        XCTAssertEqual(m.data.items.first?.date, "2026-12-17")
        XCTAssertEqual(m.data.items.first?.time, 900)
        m.moveItem("e", from: "2026-12-17", to: "2026-12-17", minutes: 960)
        XCTAssertEqual(m.moveUndo.count, 2)
        m.undoMove()
        XCTAssertEqual(m.data.items.first?.time, 900)
        m.undoMove()
        XCTAssertEqual(m.data.items.first?.date, "2026-12-15")
        XCTAssertEqual(m.data.items.first?.time, 600)
        XCTAssertGreaterThan(m.data.items.first!.updatedAt, 1)   // undo is a fresh edit, so it syncs out
        m.undoMove()                                            // empty stack: no-op
        XCTAssertTrue(m.moveUndo.isEmpty)
    }

    func testSyncRefusesPlainHttpToRemoteHost() {
        let m = AppModel()
        m.sync.token = { "secret" }
        Hub.override = "http://evil.example"; m.updateDevice { $0.syncEnabled = true }
        m.sync.syncNow()
        XCTAssertEqual(m.syncStatus, "Use https for remote servers")
    }

    func testSignInStoresTokenNotPassword() async throws {
        let m = AppModel()
        var stored: String?
        m.sync.storeToken = { stored = $0 }
        m.sync.token = { stored }
        let cfg = URLSessionConfiguration.ephemeral
        cfg.protocolClasses = [MockHub.self]
        m.sync.session = URLSession(configuration: cfg)
        MockHub.status = 401
        MockHub.reply = Data(#"{"error":"Wrong username or password"}"#.utf8)
        do { Hub.override = "https://hub.example"; try await m.sync.signIn(username: "alex", password: "nope nope"); XCTFail("should throw") }
        catch { XCTAssertEqual(error.localizedDescription, "Wrong username or password") }
        XCTAssertNil(stored)
        XCTAssertFalse(m.device.syncEnabled)

        MockHub.status = 200
        MockHub.reply = Data(#"{"token":"tok123","username":"alex","displayName":"Alex"}"#.utf8)
        try await m.sync.signIn(username: "alex", password: "correct horse")
        XCTAssertEqual(stored, "tok123")
        XCTAssertEqual(m.device.username, "alex")
        XCTAssertEqual(m.device.displayName, "Alex")
        XCTAssertTrue(m.device.syncEnabled)
        let body = try XCTUnwrap(MockHub.lastBody.flatMap { try JSONSerialization.jsonObject(with: $0) as? [String: Any] })
        XCTAssertEqual(MockHub.lastRequest?.url?.path, "/api/v1/login")
        XCTAssertEqual(body["platform"] as? String, "mac")
        XCTAssertFalse(String(data: try JSONEncoder().encode(Store.loadDevice()), encoding: .utf8)!.contains("correct horse"))

        m.sync.signOut()
        XCTAssertNil(stored)
        XCTAssertEqual(m.device.username, "")
        XCTAssertFalse(m.device.syncEnabled)
        MockHub.status = 200
    }
}

final class MockHub: URLProtocol {
    nonisolated(unsafe) static var reply = Data()
    nonisolated(unsafe) static var status = 200
    nonisolated(unsafe) static var lastRequest: URLRequest?
    nonisolated(unsafe) static var lastBody: Data?
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        MockHub.lastRequest = request
        if let s = request.httpBodyStream {
            s.open(); var d = Data(); var buf = [UInt8](repeating: 0, count: 4096)
            while s.hasBytesAvailable { let n = s.read(&buf, maxLength: buf.count); if n <= 0 { break }; d.append(buf, count: n) }
            s.close(); MockHub.lastBody = d
        } else { MockHub.lastBody = request.httpBody }
        client?.urlProtocol(self, didReceive: HTTPURLResponse(url: request.url!, statusCode: MockHub.status, httpVersion: nil, headerFields: nil)!, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: MockHub.reply)
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}
