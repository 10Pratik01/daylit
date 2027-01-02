import Foundation

// Data document — mirrors shared/SPEC.md. Every field has a default so older/partial JSON decodes.

func nowMs() -> Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
func newId() -> String { UUID().uuidString.lowercased() }

protocol Record: Codable, Identifiable where ID == String {
    var id: String { get }
    var updatedAt: Int64 { get set }
}

struct Profile: Codable, Equatable {
    var name = ""
    var updatedAt: Int64 = 0
}

struct ThemeColors: Codable, Equatable {
    var bg = "#0B0B0C"
    var surface = "#1A1A1C"
    var text = "#F5F2EE"
    var accent = "#FF5A1F"
}

struct Prefs: Codable, Equatable {
    var themeId = "ember"
    var custom: ThemeColors? = nil
    var glass = 0.06
    var corner = 22.0
    var waterGoal = 8
    var sleepGoal = 8.0
    var moveGoal = 30
    var readingGoal = 20
    var book = ""
    var cardOrder: [String] = []
    var hiddenCards: [String] = []
    /// "fixed" (auto-arranged by cardOrder) or "floating" (cardPositions).
    var layoutMode = "fixed"
    var cardPositions: [String: CardPos] = [:]
    var planYear: Int? = nil
    var updatedAt: Int64 = 0
}

/// Floating card spot: x as a fraction of the Today width, y in points from the top.
struct CardPos: Codable, Equatable {
    var x = 0.0
    var y = 0.0
}

/// A project with tasks (SPEC): progress = done / total; the current task is the first "doing" one.
struct ProjectTask: Codable, Equatable, Identifiable {
    var id = newId()
    var title = ""
    var status = "todo"   // todo | doing | done
}

struct Project: Record, Equatable {
    var id = newId()
    var name = ""
    var notes = ""
    var tasks: [ProjectTask] = []
    var updatedAt: Int64 = nowMs()
    var deleted = false

    var progress: (done: Int, total: Int) { (tasks.filter { $0.status == "done" }.count, tasks.count) }
    var current: ProjectTask? { tasks.first { $0.status == "doing" } }
}

struct PlanItem: Record, Equatable {
    var id = newId()
    var title = ""
    var date: String? = nil
    var time: Int? = nil
    var duration: Int? = nil
    var repeatDays: [Int] = []
    var doneDates: [String] = []
    var updatedAt: Int64 = nowMs()
    var deleted = false
    /// Last day (inclusive) for an item that spans several days, or the day a repeat stops. nil = single day / repeats forever.
    var endDate: String? = nil
    /// When it was added (ms); lets Today's Day record show "added that day".
    var createdAt: Int64? = nil
    var alarm: Int? = nil         // minutes before the start to ring (v1.3); nil = no alarm. No time → rings at 9:00
}

struct ListItem: Record, Equatable {
    var id = newId()
    var title = ""
    var done = false
    var createdAt: Int64 = nowMs()
    var updatedAt: Int64 = nowMs()
    var deleted = false
}

struct Top3Slot: Codable, Equatable {
    var text = ""
    var done = false
}

struct DayLog: Record, Equatable {
    var id: String               // yyyy-MM-dd
    var water = 0
    var sleep: Double? = nil
    var move: [Int] = []
    var pages = 0
    var mood: Int? = nil
    var energy: Int? = nil
    var line = ""
    var top3: [Top3Slot] = [Top3Slot(), Top3Slot(), Top3Slot()]
    var updatedAt: Int64 = 0
}

struct Habit: Record, Equatable {
    var id = newId()
    var name = ""
    var days: [Int] = [1, 2, 3, 4, 5, 6, 7]
    var doneDates: [String] = []
    var updatedAt: Int64 = nowMs()
    var deleted = false
    var order: Double? = nil    // rank in the habit list (v1.2); nil sorts by list position
}

struct Streak: Record, Equatable {
    var id = newId()
    var name = ""
    var start = DateKey.today
    var updatedAt: Int64 = nowMs()
    var deleted = false
}

struct GoalStep: Codable, Equatable, Identifiable {
    var id = newId()
    var title = ""
    var done = false
}

struct Goal: Record, Equatable {
    var id = newId()
    var year = 2027
    var title = ""
    var steps: [GoalStep] = []
    var updatedAt: Int64 = nowMs()
    var deleted = false
}

struct YearPlan: Record, Equatable {
    var id: String               // "2027"
    var word = ""
    var tagline = ""
    var ratings: [String: Int] = [:]
    var updatedAt: Int64 = 0
}

struct Note: Record, Equatable {
    var id = newId()
    var title = ""
    var body = ""
    var pinned = false
    var createdAt: Int64 = nowMs()
    var updatedAt: Int64 = nowMs()
    var deleted = false
}

struct TrackerEntry: Codable, Equatable {
    var checks: [Int] = []
    var value = 0.0
    var text = ""
}

enum TrackerPeriod: String, Codable, CaseIterable { case day, week, month }
enum TrackerKind: String, Codable, CaseIterable { case checklist, counter, number, text }

struct Tracker: Record, Equatable {
    var id = newId()
    var name = ""
    var period: TrackerPeriod = .week
    var kind: TrackerKind = .checklist
    var items: [String] = []
    var goal: Double? = nil
    var unit = ""
    var entries: [String: TrackerEntry] = [:]
    var updatedAt: Int64 = nowMs()
    var deleted = false
}

struct PlannerData: Codable, Equatable {
    var schema = 1
    var profile = Profile()
    var prefs = Prefs()
    var items: [PlanItem] = []
    var list: [ListItem] = []
    var days: [DayLog] = []
    var habits: [Habit] = []
    var streaks: [Streak] = []
    var goals: [Goal] = []
    var years: [YearPlan] = []
    var notes: [Note] = []
    var trackers: [Tracker] = []
    var projects: [Project] = []
}

// MARK: - Lenient decoding (missing keys → defaults)

extension KeyedDecodingContainer {
    func v<T: Decodable>(_ key: Key, _ fallback: T) -> T {
        ((try? decodeIfPresent(T.self, forKey: key)) ?? nil) ?? fallback
    }
}

private struct AnyKey: CodingKey {
    var stringValue: String; var intValue: Int? { nil }
    init(_ s: String) { stringValue = s }
    init?(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
}

/// Decodes `T` by encoding a default instance, overlaying the keys present in JSON, then decoding — so any missing key keeps its default.
/// shortcut: costs an extra JSON round-trip per record; fine for a personal planner, revisit if documents reach many MB.
enum Lenient {
    static func decode<T: Codable>(_ type: T.Type, from json: Any, defaults: T) -> T? {
        guard var base = (try? JSONSerialization.jsonObject(with: JSONEncoder().encode(defaults))) as? [String: Any],
              let given = json as? [String: Any] else { return nil }
        for (k, val) in given where !(val is NSNull) || base[k] is NSNull || base[k] == nil { base[k] = val }
        guard let data = try? JSONSerialization.data(withJSONObject: base) else { return nil }
        return try? JSONDecoder().decode(T.self, from: data)
    }
}

extension PlannerData {
    /// Tolerant load: unknown keys ignored, missing keys defaulted, a broken record is dropped instead of failing the file.
    static func load(from data: Data) throws -> PlannerData {
        guard let root = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw CocoaError(.fileReadCorruptFile)
        }
        var d = PlannerData()
        func arr<T: Codable>(_ key: String, _ make: () -> T) -> [T] {
            ((root[key] as? [Any]) ?? []).compactMap { Lenient.decode(T.self, from: $0, defaults: make()) }
        }
        if let p = root["profile"], let v = Lenient.decode(Profile.self, from: p, defaults: Profile()) { d.profile = v }
        if let p = root["prefs"], let v = Lenient.decode(Prefs.self, from: p, defaults: Prefs()) { d.prefs = v }
        d.items = arr("items") { PlanItem() }
        d.list = arr("list") { ListItem() }
        d.days = arr("days") { DayLog(id: "") }.filter { !$0.id.isEmpty }
        d.habits = arr("habits") { Habit() }
        d.streaks = arr("streaks") { Streak() }
        d.goals = arr("goals") { Goal() }
        d.years = arr("years") { YearPlan(id: "") }.filter { !$0.id.isEmpty }
        d.notes = arr("notes") { Note() }
        d.trackers = arr("trackers") { Tracker() }
        d.projects = arr("projects") { Project() }
        return d
    }

    func encoded(pretty: Bool = false) throws -> Data {
        let e = JSONEncoder()
        e.outputFormatting = pretty ? [.prettyPrinted, .sortedKeys] : [.sortedKeys]
        return try e.encode(self)
    }
}

// MARK: - Merge (SPEC: per record last-write-wins, tie → incoming)

enum Merge {
    static func records<T: Record>(_ local: [T], _ incoming: [T]) -> [T] {
        var out = local
        var index = Dictionary(local.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
        for r in incoming {
            if let i = index[r.id] {
                if r.updatedAt >= out[i].updatedAt { out[i] = r }
            } else {
                index[r.id] = out.count
                out.append(r)
            }
        }
        return out
    }

    static func data(_ a: PlannerData, _ b: PlannerData) -> PlannerData {
        var m = a
        if b.profile.updatedAt >= a.profile.updatedAt { m.profile = b.profile }
        if b.prefs.updatedAt >= a.prefs.updatedAt { m.prefs = b.prefs }
        m.items = records(a.items, b.items)
        m.list = records(a.list, b.list)
        m.days = records(a.days, b.days)
        m.habits = records(a.habits, b.habits)
        m.streaks = records(a.streaks, b.streaks)
        m.goals = records(a.goals, b.goals)
        m.years = records(a.years, b.years)
        m.notes = records(a.notes, b.notes)
        m.trackers = records(a.trackers, b.trackers)
        m.projects = records(a.projects, b.projects)
        return m
    }
}
