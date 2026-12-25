import SwiftUI
import WidgetKit

/// Owns the document for the active environment. Every mutation bumps the record's `updatedAt` (merge depends on it).
@MainActor @Observable
final class AppModel {
    var data: PlannerData
    var device: DeviceSettings
    var now = Date()
    var syncStatus = ""
    /// Week-calendar undo: each entry is an item as it was before a drag (SPEC). Local only, newest last.
    var moveUndo: [PlanItem] = []

    @ObservationIgnored private var saveTask: Task<Void, Never>?
    @ObservationIgnored private var ticker: Timer?
    @ObservationIgnored private var watcher: DispatchSourceFileSystemObject?
    @ObservationIgnored private var lastWrite = Date.distantPast
    @ObservationIgnored private var reloadTask: Task<Void, Never>?
    @ObservationIgnored private var widgetTask: Task<Void, Never>?
    @ObservationIgnored lazy var sync = SyncService(model: self)

    var today: String { DateKey.key(now) }
    var theme: Theme { Theme(data.prefs) }

    init() {
        let dev = Store.loadDevice()
        device = dev
        if let d = Store.load(env: dev.env) { data = d } else { data = Seed.initial(); Store.save(data, env: dev.env) }
        ticker = Timer.scheduledTimer(withTimeInterval: 20, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.now = Date() }
        }
        watchFolder()
        sync.start()
    }

    // MARK: persistence

    func mutate(_ change: (inout PlannerData) -> Void) {
        change(&data)
        scheduleSave()
    }

    private func scheduleSave() {
        saveTask?.cancel()
        saveTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(350))
            guard !Task.isCancelled else { return }
            self?.saveNow()
        }
    }

    func saveNow() {
        saveTask?.cancel()
        lastWrite = Date()
        let merged = Store.save(data, env: device.env)
        if merged != data { data = merged }
        refreshWidgets()
        sync.changed()
    }

    /// Widgets re-render in their own process; one refresh after a burst of edits is enough (and spares WidgetKit's reload budget).
    func refreshWidgets() {
        widgetTask?.cancel()
        widgetTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(1500))
            guard !Task.isCancelled, self != nil else { return }
            WidgetCenter.shared.reloadAllTimelines()
        }
    }

    /// One save fires several folder events (temp file, rename, backup); reload once after they settle.
    private func scheduleReload() {
        reloadTask?.cancel()
        reloadTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
            self?.reloadFromDisk()
        }
    }

    /// Picks up writes made by the widget extension.
    func reloadFromDisk() {
        guard Date().timeIntervalSince(lastWrite) > 1, let disk = Store.load(env: device.env) else { return }
        let merged = Merge.data(data, disk)
        if merged != data { data = merged }
    }

    private func watchFolder() {
        let fd = open(Store.folder.path, O_EVTONLY)
        guard fd >= 0 else { return }
        let src = DispatchSource.makeFileSystemObjectSource(fileDescriptor: fd, eventMask: .write, queue: .main)
        src.setEventHandler { [weak self] in MainActor.assumeIsolated { self?.scheduleReload() } }
        src.setCancelHandler { close(fd) }
        src.resume()
        watcher = src
    }

    func setMode(_ mode: DeviceSettings.Mode) {
        guard mode != device.mode else { return }
        saveNow()
        device.mode = mode
        Store.saveDevice(device)
        data = Store.load(env: device.env) ?? (mode == .combined ? PlannerData() : Seed.initial())
        WidgetCenter.shared.reloadAllTimelines()
        sync.changed()
    }

    func updateDevice(_ change: (inout DeviceSettings) -> Void) {
        change(&device)
        Store.saveDevice(device)
    }

    func replaceAll(with d: PlannerData) {
        data = d
        // Bump everything so a restore wins over older synced copies.
        let t = nowMs()
        data.profile.updatedAt = t; data.prefs.updatedAt = t
        for i in data.items.indices { data.items[i].updatedAt = t }
        for i in data.list.indices { data.list[i].updatedAt = t }
        for i in data.days.indices { data.days[i].updatedAt = t }
        for i in data.habits.indices { data.habits[i].updatedAt = t }
        for i in data.streaks.indices { data.streaks[i].updatedAt = t }
        for i in data.goals.indices { data.goals[i].updatedAt = t }
        for i in data.years.indices { data.years[i].updatedAt = t }
        for i in data.notes.indices { data.notes[i].updatedAt = t }
        for i in data.trackers.indices { data.trackers[i].updatedAt = t }
        // Write over the file directly: a restore must not be merged with what it replaces.
        lastWrite = Date()
        if let out = try? data.encoded() { try? out.write(to: Store.dataURL(device.env), options: .atomic) }
        WidgetCenter.shared.reloadAllTimelines()
        sync.changed()
    }

    // MARK: calendar moves

    func moveItem(_ id: String, from day: String, to target: String, minutes: Int) {
        guard let old = data.items.first(where: { $0.id == id }) else { return }
        let new = old.moved(from: day, to: target, minutes: minutes)
        guard new.date != old.date || new.time != old.time || new.repeatDays != old.repeatDays else { return }
        moveUndo.append(old)
        if moveUndo.count > 50 { moveUndo.removeFirst() }
        mutate { d in if let i = d.items.firstIndex(where: { $0.id == id }) { d.items[i] = new } }
    }

    func undoMove() {
        guard var old = moveUndo.popLast() else { return }
        old.updatedAt = nowMs()   // newer than the move, so the undo also wins on other devices
        mutate { d in if let i = d.items.firstIndex(where: { $0.id == old.id }) { d.items[i] = old } }
    }

    // MARK: generic record helpers

    func update<T: Record>(_ kp: WritableKeyPath<PlannerData, [T]>, _ id: String, _ change: (inout T) -> Void) {
        mutate { d in
            guard let i = d[keyPath: kp].firstIndex(where: { $0.id == id }) else { return }
            change(&d[keyPath: kp][i])
            d[keyPath: kp][i].updatedAt = nowMs()
        }
    }

    func add<T: Record>(_ kp: WritableKeyPath<PlannerData, [T]>, _ r: T) {
        mutate { $0[keyPath: kp].append(r) }
    }

    func updateDay(_ k: String, _ change: (inout DayLog) -> Void) {
        mutate { d in
            if let i = d.days.firstIndex(where: { $0.id == k }) {
                change(&d.days[i]); d.days[i].updatedAt = nowMs()
            } else {
                var log = DayLog(id: k); change(&log); log.updatedAt = nowMs(); d.days.append(log)
            }
        }
    }

    func updatePrefs(_ change: (inout Prefs) -> Void) {
        mutate { change(&$0.prefs); $0.prefs.updatedAt = nowMs() }
    }

    func updateProfile(_ change: (inout Profile) -> Void) {
        mutate { change(&$0.profile); $0.profile.updatedAt = nowMs() }
    }

    func updateYear(_ y: Int, _ change: (inout YearPlan) -> Void) {
        mutate { d in
            let id = String(y)
            if let i = d.years.firstIndex(where: { $0.id == id }) {
                change(&d.years[i]); d.years[i].updatedAt = nowMs()
            } else {
                var p = YearPlan(id: id); change(&p); p.updatedAt = nowMs(); d.years.append(p)
            }
        }
    }

    // MARK: domain actions

    /// Adds a natural-language line. `forceItem` = quick-add contexts where everything becomes a plan item.
    @discardableResult
    func addEntry(_ text: String, ref: String? = nil, defaultDate: String? = nil, forceItem: Bool = false) -> Parsed? {
        guard var p = NLParser.parse(text, ref: ref ?? today, defaultDate: defaultDate) else { return nil }
        if forceItem && p.kind == .list { p = Parsed(kind: .item, title: p.title, date: defaultDate ?? today, time: nil, duration: nil, repeatDays: []) }
        switch p.kind {
        case .item:
            add(\.items, PlanItem(title: p.title, date: p.date, time: p.time, duration: p.duration, repeatDays: p.repeatDays))
        case .list:
            add(\.list, ListItem(title: p.title))
        }
        return p
    }

    func toggleItem(_ id: String, on k: String) {
        update(\.items, id) { it in
            if let i = it.doneDates.firstIndex(of: k) { it.doneDates.remove(at: i) } else { it.doneDates.append(k) }
        }
    }

    func toggleHabit(_ id: String, on k: String) {
        update(\.habits, id) { h in
            if let i = h.doneDates.firstIndex(of: k) { h.doneDates.remove(at: i) } else { h.doneDates.append(k) }
        }
    }

    func delete<T: Record>(_ kp: WritableKeyPath<PlannerData, [T]>, _ id: String) where T: Deletable {
        update(kp, id) { $0.deleted = true }
    }
}

protocol Deletable { var deleted: Bool { get set } }
extension PlanItem: Deletable {}
extension ListItem: Deletable {}
extension Habit: Deletable {}
extension Streak: Deletable {}
extension Goal: Deletable {}
extension Note: Deletable {}
extension Tracker: Deletable {}
extension Project: Deletable {}

enum Seed {
    /// First launch: habits from the reference so the dashboard isn't empty. Everything is editable/deletable.
    static func initial() -> PlannerData {
        var d = PlannerData()
        d.habits = ["Move for 30 minutes", "Read before bed", "Phone down by 10", "Plan tomorrow"].map { Habit(name: $0) }
        return d
    }
}
